use super::*;

pub(super) fn clean_line(s: &str) -> String {
    s.replace('\r', "").replace('\n', " ")
}

pub(crate) fn escape_dlg_text(s: &str) -> String {
    s.replace('\r', "").replace('\n', "\\n")
}

/// Kích thước một region gốc (KSubWorld.cpp:40-41: 512x1024).
pub(super) const SYNC_REGION_WIDTH: i32 = 512;
pub(super) const SYNC_REGION_HEIGHT: i32 = 1024;

/// Kiểm tra tọa độ (ax, ay) có nằm trong vùng 3x3 region quanh (bx, by) hay không (KRegion::m_nConnectRegion[8]).
pub(crate) fn in_sync_region(ax: i32, ay: i32, bx: i32, by: i32) -> bool {
    (ax.div_euclid(SYNC_REGION_WIDTH) - bx.div_euclid(SYNC_REGION_WIDTH)).abs() <= 1
        && (ay.div_euclid(SYNC_REGION_HEIGHT) - by.div_euclid(SYNC_REGION_HEIGHT)).abs() <= 1
}

pub(super) fn make_town_portal_item(
    catalog: &ItemCatalog,
    uid: u32,
) -> Option<crate::item::ItemInstance> {
    catalog
        .make_lua_item(ITEM_GENRE_TOWNPORTAL, 0, 0, 1, 0, uid)
        .or_else(|| catalog.make_good_instance(446, uid).map(|(it, _)| it))
}

pub(super) fn grant_town_portals(
    catalog: &ItemCatalog,
    stats: &mut CharacterStats,
    count: i32,
    mut next_uid: impl FnMut() -> u32,
) -> i32 {
    let mut granted = 0;
    for _ in 0..count.max(0) {
        let Some(item) = make_town_portal_item(catalog, next_uid()) else {
            break;
        };
        if stats.add_to_bag(item).is_ok() {
            granted += 1;
        } else {
            break;
        }
    }
    granted
}

/// Đường xử lý duy nhất cho Thổ Địa Phù (`use_portal`, `usepotion`, `useitem`).
/// Khớp gốc `KItemList::EatMecidine` (KItemList.cpp:1041-1080) & `KPlayer::UseTownPortal` (KPlayer.cpp:4460):
/// - Chỉ dùng được khi còn sống, đang ở trạng thái chiến đấu (`fight_state != 0`), và không bị `DisabledUseTownP`.
/// - Trừ vật phẩm Thổ Địa Phù trong hành trang.
/// - Nếu đang ngồi (`MoveState::Sit`), tự động đứng dậy (`MoveState::Stand`).
pub(super) fn try_use_town_portal(
    world: &World,
    name: &str,
    role: &mut Role,
    consume: impl FnOnce(&mut CharacterStats) -> bool,
    no_item_reply: &str,
    ok_line: impl FnOnce(i32) -> String,
) -> Result<String, String> {
    if role.stats.is_dead() {
        return Err("fail player_dead\n".to_string());
    }
    if role.stats.fight_state == 0 {
        return Err(
            "msg Không thể sử dụng Thổ Địa Phù ngoài khu vực chiến đấu!\nfail not_in_combat\n"
                .to_string(),
        );
    }
    if role.stats.disabled_use_town_p {
        return Err(
            "msg Tại khu vực này không thể sử dụng Thổ Địa Phù!\nfail town_portal_disabled\n"
                .to_string(),
        );
    }
    if !consume(&mut role.stats) {
        return Err(no_item_reply.to_string());
    }
    if role.stats.move_state == MoveState::Sit {
        role.stats.move_state = MoveState::Stand;
    }
    let target_town = if world.revive_positions.contains_key(&role.stats.rev_pos)
        || world.default_revive.contains_key(&role.stats.rev_pos.0)
    {
        role.stats.rev_pos.0
    } else {
        53
    };
    let (rw, rx, ry) = world.resolve_revive_pos(target_town, role.stats.rev_pos.1, 53);
    // Preserve `portal_pos` for `ReturnFromPortal` (PR #86 / `KPlayer::UseTownPortal` `0x080c6c20`).
    role.stats.portal_pos = Some(crate::player::PortalPos {
        world: role.world,
        x: role.x,
        y: role.y,
        remaining_frames: crate::player::TOWN_PORTAL_TIME_FRAMES,
    });
    role.world = rw;
    role.x = rx;
    role.y = ry;
    role.stats.set_fight_state(0);
    role.last_trap_id = 0;
    role.open_box_at = None;
    role.open_shop_at = None;
    role.open_shop_id = 0;
    role.open_ktc = false;
    role.dialog = None;
    role.stat_dirty = false;
    {
        let mut npcs = world.npcs.lock().expect("npcs");
        for npc in npcs.iter_mut() {
            if npc.aggro.as_deref() == Some(name) {
                npc.aggro = None;
            }
        }
    }
    let rem = role.stats.bag_genre_count(ITEM_GENRE_TOWNPORTAL);
    Ok(format!(
        "warp {rw} {rx} {ry}\nmsg Sử dụng Thổ Địa Phù hồi thành an toàn! (Còn {rem} lá)\n{}{}{}",
        role.stats.stat_line(&world.player_tables),
        role.stats.inv_lines(),
        ok_line(rw),
    ))
}

/// Mirrors `tasklink_goods.lua` (206: Địa Đồ chí) and `tasklink_goods_secret.lua` (213: Mật chí)
/// when granted directly without ground pickup: increments task `1025` (if on matching Dã Tẩu
/// type-4 quest) or `1027` (SHXT map shard), emits authentic red `!` system messages, and NEVER
/// adds a slot to the F4 bag.
pub(super) fn apply_virtual_map_scroll(role: &mut Role, particular: u16, out: &mut String) {
    let want_sub = if particular == 213 { 2 } else { 1 };
    let task_type = role.stats.tasks.get(&1021).copied().unwrap_or(0);
    let task_world = role.stats.tasks.get(&1031).copied().unwrap_or(0);
    let task_sub = role.stats.tasks.get(&1032).copied().unwrap_or(0) & 0xff;
    let is_matching = task_type == 4 && task_world == role.world && task_sub == want_sub;
    let item_label = if particular == 213 {
        "Thần Bí Lộ Chí"
    } else {
        "Thần bí đồ chí"
    };
    if is_matching {
        let num = role.stats.tasks.get(&1025).copied().unwrap_or(0) + 1;
        role.stats.tasks.insert(1025, num);
        let kind_label = if particular == 213 { "Mật chí" } else { "Địa Đồ chí" };
        out.push_str(&format!(
            "msg Công bố: Bạn nhận được một tấm {kind_label}! Hiện tại bạn có tổng cộng {num} tấm.\n"
        ));
    } else {
        let shards = role.stats.tasks.get(&1027).copied().unwrap_or(0) + 1;
        role.stats.tasks.insert(1027, shards);
        out.push_str(&format!(
            "msg Công bố: Bạn nhận được một mảnh bản đồ Sơn Hà Xã Tắc! Hiện tại bạn có tổng cộng {shards} mảnh.\n"
        ));
    }
    out.push_str(&format!("chat_sys Bạn nhận được một cái {item_label}\n"));
    out.push_str(&format!(
        "task 1025 {}\ntask 1027 {}\n",
        role.stats.tasks.get(&1025).copied().unwrap_or(0),
        role.stats.tasks.get(&1027).copied().unwrap_or(0)
    ));
}

/// Shared execution path for usable `magicscript` (`genre == 6`) items from `useitem` and `usepotion`.
/// Mirrors `KItemList::EatMecidine` (`0x0807c190`): runs Lua `"main"` with `nItemIdx` (`uid`),
/// consumes 1 unit unless the script returns `1`, stands up if sitting, syncs `stat`/`inv`,
/// and closes trade on map change.
fn execute_magic_script_item(
    world: &World,
    name: &str,
    uid: u32,
    script: String,
    ok_line: &str,
) -> Result<String, String> {
    let (outcome, snap) = match run_role_script_arg(world, name, &script, "main", uid as i64) {
        Ok(r) => r,
        Err(e) => return Err(format!("fail lua {}\n", clean_line(&e))),
    };
    let timed_states: Vec<(u16, i32, i32)> = outcome
        .skill_states
        .iter()
        .filter(|&&(sid, _, frames, _, _)| sid > 0 && sid <= u16::MAX as i32 && frames > 0)
        .map(|&(sid, lv, frames, _, _)| (sid as u16, lv, frames))
        .collect();
    let cast_skills = outcome.cast_skills.clone();
    let (out, other_deliveries, cast_origin, clear_aggro) = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(name).and_then(|a| a.role.as_mut()) else {
            return Err("fail enter first\n".to_string());
        };
        let prev_world = role.world;
        let prev_fight = role.stats.fight_state;
        let warped = outcome.warped.is_some();
        role.world = snap.world;
        role.x = snap.x;
        role.y = snap.y;
        role.stats = snap.stats;
        if warped {
            role.last_trap_id = 0;
        }
        let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
        let clear_aggro = warped && (prev_world != role.world || role.stats.fight_state == 0);
        // JX convention: item script returning `1` keeps the item; `0` or nil consumes 1 unit.
        let mut consumed = false;
        if outcome.return_int != Some(1) {
            if let Some(pos) = role.stats.bag.iter().position(|i| i.uid == uid) {
                if role.stats.bag[pos].count <= 1 {
                    role.stats.bag.remove(pos);
                } else {
                    role.stats.bag[pos].count -= 1;
                }
                consumed = true;
            }
        }
        if role.stats.move_state == MoveState::Sit {
            role.stats.move_state = MoveState::Stand;
        }
        let mut out = String::new();
        emit_script_outcome(
            script.clone(),
            outcome,
            role,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        // Apply timed Lua stat bonuses for buff items (e.g. Phi Tốc hoàn 261 -> attackspeed_v = 50).
        let mut bonuses_changed = false;
        for &(sid, lv, _) in &timed_states {
            if let Some(sdef) = world.player_tables.skill_def(sid) {
                let attrs = skill_attribs(world, sdef, lv.max(1));
                let (bonus, _) = crate::aura::extract_timed_bonus_from_attrs(&attrs);
                if bonus != crate::player::AuraStateBonus::default() {
                    role.stats.set_aura_bonus(sid, bonus);
                    bonuses_changed = true;
                }
            }
        }
        if bonuses_changed {
            role.stats.recalc_equip_bonuses(&world.player_tables);
            role.stat_dirty = true;
        }
        if consumed || bonuses_changed {
            if !out.lines().any(|l| l.starts_with("stat ")) || bonuses_changed {
                out.push_str(&role.stats.stat_line(&world.player_tables));
            }
            if consumed && !out.contains("inv_end\n") {
                out.push_str(&role.stats.inv_lines());
            }
        }
        let cast_origin = (role.world, role.x, role.y);
        out.push_str(ok_line);
        if prev_world != role.world {
            world.modules.on_map_change(world, &mut accounts, name);
        }
        let other_deliveries =
            apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
        (out, other_deliveries, cast_origin, clear_aggro)
    };
    if clear_aggro {
        let mut npcs = world.npcs.lock().expect("npcs");
        for npc in npcs.iter_mut() {
            if npc.aggro.as_deref() == Some(name) {
                npc.aggro = None;
            }
        }
    }
    deliver_other_script_players(world, other_deliveries);
    if !cast_skills.is_empty() {
        let (cw, cx, cy) = cast_origin;
        let now = world.frames.load(Ordering::Relaxed);
        let zero_dmg = crate::player::EvaluatedSkillDamage::default();
        let zero_ar = crate::player::AttackRatingSnapshot { base: 0, percent: 0 };
        for (sid, lv) in cast_skills {
            if let Some(sdef) = world.player_tables.skill_def(sid) {
                spawn_skill_missiles(
                    world,
                    name,
                    cw,
                    sid,
                    cx,
                    cy,
                    cx,
                    cy,
                    cx,
                    cy,
                    None,
                    lv.max(1),
                    sdef,
                    zero_ar,
                    now,
                    false,
                    0,
                    0,
                    None,
                    &zero_dmg,
                    [0; 3],
                    0,
                    now,
                );
            }
        }
    }
    Ok(out)
}

pub(crate) fn flush_pending(role: &mut Role, tables: &PlayerTables, out: &mut String) {
    for ev in role.pending_events.drain(..) {
        out.push_str(&format!("{ev}\n"));
    }
    for msg in role.pending_msgs.drain(..) {
        out.push_str(&format!("msg {}\n", clean_line(&msg)));
    }
    if let Some((w, x, y)) = role.pending_warp.take() {
        out.push_str(&format!("warp {w} {x} {y}\n"));
    }
    if role.inv_dirty {
        role.inv_dirty = false;
        role.stats.recalc_equip_bonuses(tables);
        role.stat_dirty = true;
        out.push_str(&role.stats.inv_lines());
    }
    if role.stat_dirty {
        role.stat_dirty = false;
        out.push_str(&role.stats.stat_line(tables));
    }
}

/// Clears legacy hardcoded Dã Tẩu task keys (9001..=9006) while preserving earned items/stats.
pub(super) fn migrate_legacy_datau_tasks(role: &mut Role) {
    for id in 9001..=9006 {
        role.stats.tasks.remove(&id);
    }
}

fn has_shenxingfu(stats: &CharacterStats) -> bool {
    stats.bag.iter().any(|i| {
        i.genre == crate::item::ITEM_GENRE_MAGIC && i.detail == 1 && i.particular == 1266
    })
}

fn push_quest_lines_and_hash(world: &World, role: &mut Role, out: &mut String) {
    let qlines = world.modules.status_lines(role);
    role.last_quest_hash = crate::listen::fnv1a_64(&qlines);
    out.push_str(&qlines);
}

/// Engine warp helper for module-triggered teleportation (`quest_tp`).
/// Resolves destination under a short `accounts` lock, computes the playable mask and safe
/// landing outside the lock, then re-validates all preconditions before committing the warp.
pub(crate) fn run_quest_tp(
    world: &World,
    name: &str,
    resolve: impl FnOnce(i32, &CharacterStats) -> Option<(i32, i32, i32, String)>,
    is_forbidden_world: impl Fn(i32) -> bool,
) -> String {
    if world.modules.is_busy(name) {
        return "msg Không thể dịch chuyển khi đang giao dịch!\nfail trading\n".to_string();
    }
    let pre_now = world.frames.load(Ordering::Relaxed);
    if world
        .quest_tp_last_tick
        .lock()
        .expect("quest_tp_last_tick")
        .get(name)
        .is_some_and(|&last| pre_now.saturating_sub(last) < QUEST_TP_COOLDOWN_TICKS)
    {
        return "msg Thần Hành Phù đang hồi, vui lòng chờ giây lát!\nfail cooldown\n".to_string();
    }
    // Phase 1: read role state and resolve destination under a short `accounts` lock.
    let (dest_world, dest_x, dest_y, map_name) = {
        let accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get(name).and_then(|a| a.role.as_ref()) else {
            return "fail enter first\n".to_string();
        };
        if role.stats.is_dead() {
            return "msg Không thể dùng Thần Hành Phù khi đang trọng thương!\nfail dead\n"
                .to_string();
        }
        if !has_shenxingfu(&role.stats) {
            return "msg Bạn cần có Thần Hành Phù trong hành trang để dịch chuyển!\nfail no_shenxingfu\n"
                .to_string();
        }
        if role.stats.level < 5 {
            return "msg Người chơi phải đạt đẳng cấp 5 trở lên mới có thể sử dụng Thần Hành Phù.\nfail low_level\n"
                .to_string();
        }
        if role.stats.disabled_use_town_p
            || role.stats.task_temps.get(&200).copied().unwrap_or(0) == 1
            || is_forbidden_world(role.world)
        {
            return "msg Bản đồ hiện tại không thể sử dụng Thần Hành Phù.\nfail forbidden_map\n"
                .to_string();
        }
        let Some((dw, dx, dy, label)) = resolve(role.world, &role.stats) else {
            return "msg Nhiệm vụ này chưa có điểm dịch chuyển hợp lệ.\nfail no_target\n"
                .to_string();
        };
        if is_forbidden_world(dw) || !world.loaded_worlds.contains_key(&dw) {
            return "msg Bản đồ đích chưa mở hoặc thuộc khu vực đặc thù, không thể dịch chuyển.\nfail dest_unavailable\n"
                .to_string();
        }
        (dw, dx, dy, label)
    };

    // Compute playable mask and safe landing OUTSIDE the global `accounts` lock.
    let playable = world.playable_mask(dest_world);
    let (wx, wy) = find_safe_quest_tp_landing(
        &world.obstacles,
        &world.real_regions,
        &world.traps,
        playable.as_deref(),
        dest_world,
        dest_x,
        dest_y,
        world.indoor_worlds.contains(&dest_world),
    )
    .or_else(|| {
        world
            .default_revive
            .get(&dest_world)
            .and_then(|&(rx, ry)| world.validate_revive_candidate(dest_world, rx, ry))
            .map(|(_, rx, ry)| (rx, ry))
    })
    .unwrap_or_else(|| world.loaded_worlds[&dest_world]);

    // Phase 2: re-validate preconditions and commit warp under a short `accounts` lock.
    if world.modules.is_busy(name) {
        return "msg Không thể dịch chuyển khi đang giao dịch!\nfail trading\n".to_string();
    }
    let now = world.frames.load(Ordering::Relaxed);
    if world
        .quest_tp_last_tick
        .lock()
        .expect("quest_tp_last_tick")
        .get(name)
        .is_some_and(|&last| now.saturating_sub(last) < QUEST_TP_COOLDOWN_TICKS)
    {
        return "msg Thần Hành Phù đang hồi, vui lòng chờ giây lát!\nfail cooldown\n".to_string();
    }
    let (out, prev_world) = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(name).and_then(|a| a.role.as_mut()) else {
            return "fail enter first\n".to_string();
        };
        if role.stats.is_dead() {
            return "msg Không thể dùng Thần Hành Phù khi đang trọng thương!\nfail dead\n"
                .to_string();
        }
        if !has_shenxingfu(&role.stats) {
            return "msg Bạn cần có Thần Hành Phù trong hành trang để dịch chuyển!\nfail no_shenxingfu\n"
                .to_string();
        }
        if role.stats.level < 5 {
            return "msg Người chơi phải đạt đẳng cấp 5 trở lên mới có thể sử dụng Thần Hành Phù.\nfail low_level\n"
                .to_string();
        }
        if role.stats.disabled_use_town_p
            || role.stats.task_temps.get(&200).copied().unwrap_or(0) == 1
            || is_forbidden_world(role.world)
        {
            return "msg Bản đồ hiện tại không thể sử dụng Thần Hành Phù.\nfail forbidden_map\n"
                .to_string();
        }
        if is_forbidden_world(dest_world) || !world.loaded_worlds.contains_key(&dest_world) {
            return "msg Bản đồ đích chưa mở hoặc thuộc khu vực đặc thù, không thể dịch chuyển.\nfail dest_unavailable\n"
                .to_string();
        }
        if role.stats.move_state == MoveState::Sit {
            role.stats.move_state = MoveState::Stand;
        }
        let prev_world = role.world;
        let prev_fight = role.stats.fight_state;
        role.world = dest_world;
        role.x = wx;
        role.y = wy;
        role.last_trap_id = 0;
        role.open_box_at = None;
        role.open_shop_at = None;
        role.open_shop_id = 0;
        role.open_ktc = false;
        role.dialog = None;
        if prev_world != dest_world {
            let mut npcs = world.npcs.lock().expect("npcs");
            for npc in npcs.iter_mut() {
                if npc.aggro.as_deref() == Some(name) {
                    npc.aggro = None;
                }
            }
        }
        let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
        migrate_legacy_datau_tasks(role);
        role.stat_dirty = false;
        let (hx, hy) = (wx / 256, wy / 512);
        let mut out = String::new();
        out.push_str(&format!("warp {dest_world} {wx} {wy}\n"));
        out.push_str(&role.stats.stat_line(&world.player_tables));
        emit_datau_lines(
            role,
            false,
            &world.modules,
            Some(&world.root),
            &world.player_tables,
            &world.item_catalog,
            &mut out,
        );
        push_quest_lines_and_hash(world, role, &mut out);
        out.push_str(&format!(
            "msg Đã dùng Thần Hành Phù dịch chuyển đến {map_name} ({hx}, {hy})!\n"
        ));
        out.push_str("ok quest_tp\n");
        (out, prev_world)
    };
    world
        .quest_tp_last_tick
        .lock()
        .expect("quest_tp_last_tick")
        .insert(name.to_string(), now);
    if prev_world != dest_world {
        push_to_world_others(
            world,
            name,
            prev_world,
            &format!("pleave {}\n", crate::team::fnv1a(name)),
        );
        trigger_mission_on_leave_world(world, name, prev_world, now);
    }
    save_account_snapshot(world, name);
    out
}

/// Tail of the reply to a move: the item that made room. The client puts it on the mouse.
pub(super) fn exchanged(other: Option<u32>) -> String {
    other.map(|uid| format!(" {uid}")).unwrap_or_default()
}

pub(super) fn emit_store_box_lines(role: &Role, out: &mut String) {
    out.push_str("box_open\n");
    out.push_str(&format!("box_cash {}\n", role.stats.store_cash));
    for it in &role.stats.store_box {
        out.push_str(&format!("box_item {}\n", it.protocol_fields(0)));
    }
    out.push_str("box_end\n");
}

pub(super) fn emit_datau_lines(
    role: &Role,
    open_ui: bool,
    modules: &crate::module::Modules,
    root: Option<&Mutex<DataRoot>>,
    tables: &PlayerTables,
    item_catalog: &ItemCatalog,
    out: &mut String,
) {
    let packed = role.stats.tasks.get(&1020).copied().unwrap_or(0) as u32;
    let times = (packed & 0xFF) as i32;
    let links = ((packed >> 8) & 0xFF) as i32;
    let loops = ((packed >> 16) & 0xFF) as i32;
    let cancels = ((packed >> 24) & 0xFF) as i32;
    let course = role.stats.tasks.get(&1028).copied().unwrap_or(0);
    let streak = loops * 400 + links * 20 + times;
    let ready = i32::from(course == 2);
    if open_ui {
        out.push_str("datau_open\n");
    }
    out.push_str(&format!("datau {streak} {course} {links} {loops} {cancels} {ready}\n"));
    let task_line = modules.datau_task_line(root, &role.stats, tables, item_catalog);
    if !task_line.is_empty() {
        out.push_str(&task_line);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_script_outcome(
    script: String,
    outcome: ScriptOutcome,
    role: &mut Role,
    tables: &PlayerTables,
    root: &Mutex<DataRoot>,
    modules: &crate::module::Modules,
    item_catalog: &ItemCatalog,
    next_uid: &AtomicU32,
    out: &mut String,
) {
    emit_script_outcome_inner(
        script,
        outcome,
        role,
        tables,
        root,
        modules,
        item_catalog,
        next_uid,
        true,
        out,
    );
}

/// Puts the items that a script gave into the bag. `out` gets a message for each one without a place.
/// True when the bag changed.
pub(super) fn give_script_items(
    outcome: &ScriptOutcome,
    role: &mut Role,
    item_catalog: &ItemCatalog,
    next_uid: &AtomicU32,
    out: &mut String,
) -> bool {
    let mut inv_changed = outcome.bag_changed;
    for it in &mut role.stats.bag {
        if it.uid >= crate::lua_vm::SCRIPT_TEMP_UID_BASE {
            it.uid = next_uid.fetch_add(1, Ordering::Relaxed);
            inv_changed = true;
        }
    }
    for &gold_id in &outcome.gold_items {
        if gold_id <= 0 {
            continue;
        }
        let uid = next_uid.fetch_add(1, Ordering::Relaxed);
        let seed = (uid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ ((gold_id as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        if let Some(item) = item_catalog.make_gold_equip_by_id(gold_id, uid, seed) {
            let iname = item.name.clone();
            if role.stats.add_to_bag(item).is_ok() {
                inv_changed = true;
            } else {
                out.push_str(&format!(
                    "msg Hành trang không đủ chỗ trống để nhận [{}]!\n",
                    clean_line(&iname)
                ));
            }
        } else {
            eprintln!("[lua] AddGoldItem: unknown gold_id={gold_id}");
        }
    }
    for spec in &outcome.added_items {
        if jx_item::is_virtual_map_scroll(spec.genre, spec.detail, spec.particular) {
            apply_virtual_map_scroll(role, spec.particular, out);
            continue;
        }
        let uid = next_uid.fetch_add(1, Ordering::Relaxed);
        if let Some(item) = item_catalog.make_lua_item_with_levels(
            spec.genre,
            spec.detail,
            spec.particular,
            spec.level,
            spec.series,
            spec.luck,
            spec.magic_levels,
            uid,
        ) {
            let iname = item.name.clone();
            if role.stats.add_to_bag(item).is_ok() {
                inv_changed = true;
            } else {
                out.push_str(&format!(
                    "msg Hành trang đã đầy, không thể nhận [{iname}]!\n"
                ));
            }
        }
    }
    for &(genre, detail, particular, count) in &outcome.ver_items {
        let mut added = false;
        let g = genre.clamp(0, 255) as u8;
        let d = detail.clamp(0, u16::MAX as i32) as u16;
        let p = particular.clamp(0, u16::MAX as i32) as u16;
        if jx_item::is_virtual_map_scroll(g, d, p) {
            for _ in 0..count.max(1) {
                apply_virtual_map_scroll(role, p, out);
            }
            continue;
        }
        for _ in 0..count.max(1) {
            let uid = next_uid.fetch_add(1, Ordering::Relaxed);
            let item = item_catalog
                .make_lua_item(g, d, p, 1, 0, uid)
                .unwrap_or_else(|| crate::item::ItemInstance {
                    uid,
                    name: format!("Vật phẩm [{genre}:{detail}:{particular}]"),
                    genre: g,
                    count: 1,
                    detail: d,
                    particular: p,
                    series: 0,
                    level: 1,
                    req_level: 1,
                    req_sex: None,
                    req_str: 0,
                    req_dex: 0,
                    req_vit: 0,
                    req_eng: 0,
                    req_series: None,
                    req_faction: None,
                    quality: 0,
                    min_dmg: 0,
                    max_dmg: 0,
                    defense: 0,
                    attack_rating_pct: 0,
                    durability: -1,
                    max_durability: 0,
                    width: 1,
                    height: 1,
                    grid_x: u8::MAX,
                    grid_y: u8::MAX,
                    grid_tab: 0,
                    gold_id: 0,
                    ma_levels: [0; 6],
                    gold_set_id: 0,
                    gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
                    price: 0,
                    obj_idx: 0,
                    icon: String::new(),
                    magic: Vec::new(),
                    magic_times: Vec::new(),
                    forbit_sell: false,
                    stack: jx_item::StackRule::NONE,
                });
            if role.stats.add_to_bag(item).is_ok() {
                added = true;
                inv_changed = true;
            }
        }
        if !added {
            out.push_str(&format!(
                "msg Hành trang đã đầy, không thể nhận vật phẩm ({genre}/{detail}/{particular})!\n"
            ));
        }
    }
    inv_changed
}

#[allow(clippy::too_many_arguments)]
fn emit_script_outcome_inner(
    script: String,
    outcome: ScriptOutcome,
    role: &mut Role,
    tables: &PlayerTables,
    root: &Mutex<DataRoot>,
    modules: &crate::module::Modules,
    item_catalog: &ItemCatalog,
    next_uid: &AtomicU32,
    close_dialog_if_none: bool,
    out: &mut String,
) {
    for m in &outcome.messages {
        out.push_str(&format!("msg {}\n", clean_line(m)));
    }
    for name in &outcome.brothers_added {
        out.push_str(&format!("friend_entry brother {} - 1\n", crate::social::wire_token(name)));
    }
    if !outcome.ladder_boards.is_empty() {
        let ids = outcome
            .ladder_boards
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!("ladder_open {ids}\n"));
    }
    let mut inv_changed = give_script_items(&outcome, role, item_catalog, next_uid, out);
    for &(uid, dur) in &outcome.durability_updates {
        if let Some(it) = role.stats.bag.iter_mut().find(|it| it.uid == uid as u32) {
            it.durability = dur;
            inv_changed = true;
        }
    }
    for &(skill_id, level, frames, state_type, keep_on_death) in &outcome.skill_states {
        if skill_id > 0 && skill_id <= u16::MAX as i32 {
            role.stats
                .apply_skill_state_full(skill_id as u16, level, frames, state_type, false, keep_on_death);
        }
    }
    if outcome.killed_player {
        crate::listen::clear_role_effects_on_death(role);
        role.open_box_at = None;
        role.open_shop_at = None;
        role.open_shop_id = 0;
        role.open_ktc = false;
    }
    if inv_changed {
        out.push_str(&role.stats.inv_lines());
    }
    if outcome.skills_changed {
        if let Some((aura_sid, old_lv)) = role.active_aura {
            let new_lv = role.stats.effective_skill_level(aura_sid, tables);
            if new_lv <= 0 {
                role.active_aura = None;
                role.stats.aura_bonuses.retain(|(id, _)| *id != aura_sid);
                role.stats.skill_states.retain(|st| st.skill_id != aura_sid);
                role.stats.recalc_equip_bonuses(tables);
                out.push_str("aura 0\n");
            } else if new_lv != old_lv {
                role.active_aura = Some((aura_sid, new_lv));
            }
        }
        let _ = role.stats.refresh_passives(tables, || root.lock().expect("root"));
    }
    out.push_str(&role.stats.stat_line(tables));
    role.stat_dirty = false;
    if outcome.skills_changed {
        out.push_str(&role.stats.skill_lines(tables));
        out.push_str("skills_end\n");
    }
    if let Some((w, x, y)) = outcome.warped {
        role.open_box_at = None;
        role.open_shop_at = None;
        role.open_shop_id = 0;
        role.open_ktc = false;
        out.push_str(&format!("warp {w} {x} {y}\n"));
        migrate_legacy_datau_tasks(role);
        emit_datau_lines(role, false, modules, Some(root), tables, item_catalog, out);
    }
    if let Some(shop_id) = outcome.open_shop {
        role.open_shop_at = Some((role.world, role.x, role.y));
        role.open_shop_id = shop_id;
        role.open_ktc = false;
        out.push_str(&format!("shop_open {shop_id} sell_qty=1\n"));
    }
    if outcome.open_box {
        role.open_box_at = Some((role.world, role.x, role.y));
        role.stats.ensure_grids_placed();
        emit_store_box_lines(role, out);
    }
    if outcome.open_enchase {
        out.push_str("enchase_open\n");
    }
    if outcome.open_tong_create {
        out.push_str("tong_create_open\n");
    }
    if outcome.force_leave_tong.is_some() {
        out.push_str("tong_none\n");
    }
    if outcome.open_datau {
        emit_datau_lines(role, true, modules, Some(root), tables, item_catalog, out);
    }
    for (obj_id, w, x, y, label) in &outcome.minimap_objs {
        out.push_str(&format!("minimap_obj {obj_id} {w} {x} {y} {}\n", clean_line(label)));
    }
    if script.to_ascii_lowercase().contains("seasonnpc") {
        emit_datau_lines(role, false, modules, Some(root), tables, item_catalog, out);
    }
    let qlines = modules.status_lines(role);
    role.last_quest_hash = crate::listen::fnv1a_64(&qlines);
    out.push_str(&qlines);
    if let Some((title, prompt, cb)) = &outcome.give_item_ui {
        role.dialog = Some(ActiveDialog::GiveItem {
            script: script.clone(),
            ok_cb: cb.clone(),
        });
        let tag = if script.to_ascii_lowercase().contains("seasonnpc") {
            "|datau"
        } else {
            ""
        };
        out.push_str(&format!(
            "give_item_ui {}|{}|{}{}\n",
            clean_line(title),
            clean_line(prompt),
            clean_line(cb),
            tag
        ));
    } else if let Some((cb, min, max, title)) = &outcome.ask_number {
        role.dialog = Some(ActiveDialog::AskNumber {
            script: script.clone(),
            callback: cb.clone(),
            min: *min,
            max: *max,
        });
        out.push_str(&format!(
            "ask_number {}|{}|{}\n",
            min,
            max,
            clean_line(title)
        ));
    } else {
        match outcome.dialog {
            Some(LuaDialog::Talk { pages, callback }) => {
                if let Some(first) = pages.first().cloned() {
                    let opt_label = if pages.len() == 1 && callback.is_empty() {
                        "Xác nhận"
                    } else {
                        "Tiếp tục đối thoại"
                    };
                    role.dialog = Some(ActiveDialog::Talk {
                        script,
                        pages,
                        cursor: 0,
                        callback,
                    });
                    out.push_str(&format!("dlg_text {}\n", escape_dlg_text(&first)));
                    out.push_str(&format!("dlg_opt 0 {opt_label}\n"));
                    out.push_str("dlg_end\n");
                } else {
                    role.dialog = None;
                    out.push_str("dlg_close\n");
                }
            }
            Some(LuaDialog::Select { text, options }) => {
                let opts = if options.is_empty() {
                    vec![("Xác nhận".to_string(), String::new())]
                } else {
                    options
                };
                role.dialog = Some(ActiveDialog::Select {
                    script,
                    options: opts.clone(),
                });
                out.push_str(&format!("dlg_text {}\n", escape_dlg_text(&text)));
                for (i, (label, _)) in opts.iter().enumerate() {
                    out.push_str(&format!("dlg_opt {i} {}\n", clean_line(label)));
                }
                out.push_str("dlg_end\n");
            }
            Some(LuaDialog::Prise { text, options }) => {
                out.push_str("dlg_close\n");
                let mut line = format!("prise_open {}", clean_line(&text).replace('|', " "));
                for (label, _, icon) in &options {
                    let clean_lbl = clean_line(label).replace(['|', '~'], " ");
                    line.push_str(&format!("|{clean_lbl}~{icon}"));
                }
                line.push('\n');
                out.push_str(&line);
                let sel_opts = options.into_iter().map(|(l, cb, _)| (l, cb)).collect();
                role.dialog = Some(ActiveDialog::Select {
                    script,
                    options: sel_opts,
                });
            }
            None => {
                if close_dialog_if_none {
                    role.dialog = None;
                    out.push_str("dlg_close\n");
                }
            }
        }
    }
}

/// Applies all touched other-player snapshots/outcomes under the caller's existing
/// `world.accounts` lock so every affected player updates atomically together.
/// Returns `(account_name, push_payload, leave_team)` for post-lock delivery & saving.
pub(super) fn apply_other_script_players_locked(
    world: &World,
    accounts: &mut HashMap<String, Account>,
    script: &str,
    others: Vec<OtherPlayerScriptUpdate>,
) -> Vec<(String, String, bool)> {
    let mut deliveries = Vec::with_capacity(others.len());
    for u in others {
        let Some(acc) = accounts.get_mut(&u.acct) else {
            continue;
        };
        if acc.active_session.is_none() {
            continue;
        }
        let Some(role) = acc.role.as_mut() else {
            continue;
        };
        let prev_world = role.world;
        let prev_fight = role.stats.fight_state;
        let bag_changed = role.stats.bag != u.stats.bag;
        let leave_team = u.outcome.leave_team;
        role.world = u.world;
        role.x = u.x;
        role.y = u.y;
        role.stats = u.stats;
        if !u.outcome.fight_state_set {
            let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
        }
        let mut push = String::new();
        emit_script_outcome_inner(
            script.to_string(),
            u.outcome,
            role,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            false,
            &mut push,
        );
        if bag_changed && !push.contains("inv_end\n") {
            push.push_str(&role.stats.inv_lines());
        }
        if prev_world != role.world {
            world.modules.on_map_change(world, accounts, &u.acct);
        }
        deliveries.push((u.acct, push, leave_team));
    }
    deliveries
}

pub(super) fn deliver_other_script_players(
    world: &World,
    deliveries: Vec<(String, String, bool)>,
) {
    for (acct, push, leave_team) in deliveries {
        if leave_team {
            crate::team::leave_party(world, &acct);
        }
        if !push.is_empty() {
            push_to_account(world, &acct, &push);
        }
        save_account_snapshot(world, &acct);
    }
}

pub(super) fn run_role_script(
    world: &World,
    acct_name: &str,
    script: &str,
    func: &str,
) -> Result<(ScriptOutcome, RoleSnapshot), String> {
    run_role_script_arg(world, acct_name, script, func, 0)
}

pub(super) fn run_role_script_arg(
    world: &World,
    acct_name: &str,
    script: &str,
    func: &str,
    arg_idx: i64,
) -> Result<(ScriptOutcome, RoleSnapshot), String> {
    run_role_script_arg_at(
        world,
        acct_name,
        script,
        func,
        arg_idx,
        world.frames.load(Ordering::Relaxed),
    )
}

fn build_lua_tong_snapshot(
    world: &World,
) -> HashMap<String, crate::lua_vm::api::tong::ScriptTongInfo> {
    let mgr = world.tongs.lock().expect("tongs");
    mgr.tongs
        .iter()
        .map(|(name, t)| {
            (
                name.clone(),
                crate::lua_vm::api::tong::ScriptTongInfo::from_tong_data(t),
            )
        })
        .collect()
}

pub(super) fn apply_script_tong_side_effects(
    world: &World,
    acct_name: &str,
    role_name: &str,
    outcome: &ScriptOutcome,
) {
    if let Some(prev_tong) = &outcome.force_leave_tong {
        let goddess = world.goddess.clone();
        let remaining_snap = {
            let mut mgr = world.tongs.lock().expect("tongs");
            mgr.force_remove_member(goddess.as_deref(), prev_tong, role_name)
                .map(|t| {
                    let members: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                    let snap = mgr.format_state_lines(&t.name).join("\n");
                    (members, snap)
                })
        };
        if let Some((members, snap)) = remaining_snap {
            let mut accounts = world.accounts.lock().expect("accounts");
            for mn in members {
                if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                    if ma != acct_name {
                        if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                            mr.pending_events.push(snap.clone());
                        }
                    }
                }
            }
        }
    }
    if !outcome.tong_messages.is_empty() {
        let mut accounts = world.accounts.lock().expect("accounts");
        for (tong_name, msg) in &outcome.tong_messages {
            let ev = format!("chat tong Bang_hội {}", clean_line(msg));
            for acc in accounts.values_mut() {
                if acc.active_session.is_none() {
                    continue;
                }
                if let Some(r) = acc.role.as_mut() {
                    if r.stats.tong_name == *tong_name {
                        r.pending_events.push(ev.clone());
                    }
                }
            }
        }
    }
}

pub(super) fn run_role_script_arg_at(
    world: &World,
    acct_name: &str,
    script: &str,
    func: &str,
    arg_idx: i64,
    now: u64,
) -> Result<(ScriptOutcome, RoleSnapshot), String> {
    let caller_pid = crate::team::fnv1a(acct_name);
    // Lock `root` alone and release before locking `accounts` (never nest `root` -> `accounts`,
    // because passive refresh locks `accounts` -> `root`).
    let may_switch_player = func.contains("PlayerIndex") || {
        let root = world.root.lock().expect("root");
        crate::lua_vm::script_may_switch_player_index(&root, script)
    };
    let (mut pv, pid_to_acct, other_views) = {
        let accounts = world.accounts.lock().expect("accounts");
        let role = accounts
            .get(acct_name)
            .and_then(|a| a.role.as_ref())
            .ok_or_else(|| "enter first".to_string())?;
        // Lock order: accounts -> teams.
        let teams = world.teams.lock().expect("teams");
        let build_team = |acct: &str| {
            teams
                .team_of(acct)
                .map(|t| crate::lua_vm::ScriptTeamView {
                    id: t.id,
                    is_leader: t.leader == acct,
                    members: t.people().iter().map(|p| crate::team::fnv1a(p)).collect(),
                })
                .unwrap_or_default()
        };
        let caller_view = ScriptPlayerView {
            name: role.name.clone(),
            team: build_team(acct_name),
            world: role.world,
            x: role.x,
            y: role.y,
            stats: role.stats.clone(),
        };
        let mut pid_to_acct = HashMap::new();
        let mut other_views = HashMap::new();
        if may_switch_player {
            for (other_acct, acc) in accounts.iter() {
                if other_acct == acct_name || acc.active_session.is_none() {
                    continue;
                }
                let Some(other_role) = acc.role.as_ref() else {
                    continue;
                };
                let pid = crate::team::fnv1a(other_acct);
                if pid == 0 || pid == caller_pid {
                    continue;
                }
                pid_to_acct.insert(pid, other_acct.clone());
                other_views.insert(
                    pid,
                    ScriptPlayerView {
                        name: other_role.name.clone(),
                        team: build_team(other_acct),
                        world: other_role.world,
                        x: other_role.x,
                        y: other_role.y,
                        stats: other_role.stats.clone(),
                    },
                );
            }
        }
        (caller_view, pid_to_acct, other_views)
    };
    let world_snap = build_lua_world_snapshot(world, acct_name);
    let tong_snap = build_lua_tong_snapshot(world);
    let multi = {
        let _snap_guard = crate::lua_vm::push_world_snapshot(world_snap);
        let root = world.root.lock().expect("root");
        crate::lua_vm::api::tong::with_tong_snapshot(tong_snap, || {
            crate::lua_vm::run_script_multi(
                &root,
                &world.player_tables,
                &world.loaded_worlds,
                script,
                func,
                arg_idx,
                caller_pid,
                &mut pv,
                other_views,
            )
        })?
    };
    if multi.caller.leave_team {
        crate::team::leave_party(world, acct_name);
    }
    apply_script_tong_side_effects(world, acct_name, &pv.name, &multi.caller);
    if !multi.caller.married_pairs.is_empty() {
        let mut pending = world.pending_dismiss_mates.lock().expect("pending_dismiss_mates");
        for (a, b) in &multi.caller.married_pairs {
            if pending.get(a).is_some_and(|d| d == b) {
                pending.remove(a);
            }
            if pending.get(b).is_some_and(|d| d == a) {
                pending.remove(b);
            }
        }
    }
    if !multi.caller.dismissed_offline_mates.is_empty() {
        let mut accounts = world.accounts.lock().expect("accounts");
        let mut pending = world.pending_dismiss_mates.lock().expect("pending_dismiss_mates");
        for (divorcer, offline_mate) in &multi.caller.dismissed_offline_mates {
            let mut cleared_in_mem = false;
            for acc in accounts.values_mut() {
                if acc.active_session.is_none() {
                    if let Some(r) = acc.role.as_mut() {
                        if r.name == *offline_mate && r.stats.mate_name == *divorcer {
                            r.stats.mate_name.clear();
                            cleared_in_mem = true;
                        }
                    }
                }
            }
            // Only enqueue pending dismissal when we couldn't clear in memory, or when
            // Goddess is enabled (so a later LoadRole from Goddess won't resurrect mate_name).
            if !cleared_in_mem || world.goddess.is_some() {
                pending.insert(offline_mate.clone(), divorcer.clone());
            }
        }
    }
    let has_mission_hook = multi.caller.mission_ops.iter().any(|op| {
        matches!(
            op,
            crate::lua_vm::MissionOp::Join { .. }
                | crate::lua_vm::MissionOp::DelPlayer { .. }
                | crate::lua_vm::MissionOp::Open { .. }
                | crate::lua_vm::MissionOp::Run { .. }
                | crate::lua_vm::MissionOp::Close { .. }
        )
    });
    if has_mission_hook {
        // Flush the caller's pre-hook mutations (e.g. `BT_SetData(PL_BATTLECAMP, camp)`)
        // before running `JoinMission` / `OnLeave` / `RunMission` / `EndMission`, then
        // refresh `pv` from the post-hook role so callers don't clobber hook side effects.
        let mut accounts = world.accounts.lock().expect("accounts");
        if let Some(role) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) {
            role.world = pv.world;
            role.x = pv.x;
            role.y = pv.y;
            role.stats = pv.stats.clone();
        }
    }
    // Mission hooks can modify other party members (JoinMission, OnLeave).
    // Commit the script's changes before invoking those hooks, otherwise the
    // caller would later overwrite their results with the older snapshots.
    let mut others = Vec::with_capacity(multi.others.len());
    for (pid, (view, out)) in multi.others {
        if let Some(other_acct) = pid_to_acct.get(&pid) {
            others.push(OtherPlayerScriptUpdate {
                acct: other_acct.clone(),
                world: view.world,
                x: view.x,
                y: view.y,
                stats: view.stats,
                outcome: out,
            });
        }
    }
    if has_mission_hook && !others.is_empty() {
        let deliveries = {
            let mut accounts = world.accounts.lock().expect("accounts");
            apply_other_script_players_locked(world, &mut accounts, script, std::mem::take(&mut others))
        };
        deliver_other_script_players(world, deliveries);
    }
    apply_mission_and_npc_ops(world, acct_name, &multi.caller, now);
    if has_mission_hook {
        let accounts = world.accounts.lock().expect("accounts");
        if let Some(role) = accounts.get(acct_name).and_then(|a| a.role.as_ref()) {
            pv.world = role.world;
            pv.x = role.x;
            pv.y = role.y;
            pv.stats = role.stats.clone();
        }
    }
    Ok((
        multi.caller,
        RoleSnapshot {
            world: pv.world,
            x: pv.x,
            y: pv.y,
            stats: pv.stats,
            others,
        },
    ))
}

/// Matches `KPlayer::AddSkillPoint` (`0x080ca3e0`): when a skill defines `LevelUpScript`,
/// check basic/learned/exp/point preconditions, then run `main(1)` on the script.
/// The script itself enforces `mlvl > 19` and prerequisite skills, calls `AddMagic` and
/// `AddMagicPoint(-1)`, and sends `Msg2Player` on failure. Do not deduct a point twice
/// or run the Rust `max_level`/`req_level` checks.
fn add_skill_with_script(
    world: &World,
    acct_name: &str,
    skill_id: u16,
    level_up_script: &str,
) -> (String, bool) {
    let old_lv = {
        let accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get(acct_name).and_then(|a| a.role.as_ref()) else {
            return ("fail enter first\n".to_string(), false);
        };
        if CharacterStats::is_basic_attack(skill_id) {
            return ("fail cannot_upgrade_basic\n".to_string(), false);
        }
        if world.player_tables.skill_def(skill_id).is_some_and(|d| d.is_exp_skill) {
            return ("fail is_exp_skill\n".to_string(), false);
        }
        let lv = role.stats.have_magic(skill_id);
        if lv < 0 {
            return ("fail not_learned\n".to_string(), false);
        }
        if role.stats.skill_points < 1 {
            return ("fail no_skill_point\n".to_string(), false);
        }
        lv
    };
    let (outcome, snap) = match run_role_script_arg(world, acct_name, level_up_script, "main", 1) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("[gameserver] addskill script {level_up_script} failed: {err}");
            return ("fail level_up_script\n".to_string(), false);
        }
    };
    let new_lv = snap.stats.have_magic(skill_id);
    let (points_changed, other_deliveries) = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) else {
            return ("fail enter first\n".to_string(), false);
        };
        let pts_changed = role.stats.skill_points != snap.stats.skill_points;
        role.stats = snap.stats;
        let deliveries =
            apply_other_script_players_locked(world, &mut accounts, level_up_script, snap.others);
        (pts_changed, deliveries)
    };
    deliver_other_script_players(world, other_deliveries);
    let mut out = String::new();
    for m in &outcome.messages {
        out.push_str(&format!("msg {}\n", clean_line(m)));
    }
    if new_lv > old_lv || points_changed {
        let accounts = world.accounts.lock().expect("accounts");
        if let Some(role) = accounts.get(acct_name).and_then(|a| a.role.as_ref()) {
            out.push_str(&role.stats.stat_line(&world.player_tables));
            out.push_str(&role.stats.skill_lines(&world.player_tables));
        }
        out.push_str(&format!("ok addskill {skill_id}\n"));
        (out, true)
    } else {
        out.push_str("fail level_up_script\n");
        (out, false)
    }
}

pub(super) fn build_lua_world_snapshot(world: &World, acct_name: &str) -> crate::lua_vm::LuaWorldSnapshot {
    let player_count = world.online_count.load(Ordering::Relaxed) as usize;
    let server_name = std::env::var("JX_SERVER_NAME").unwrap_or_else(|_| "JXOnline".to_string());
    let self_player_id = if acct_name.is_empty() {
        0
    } else {
        crate::team::fnv1a(acct_name)
    };
    let (missions, world_mission_values, world_mission_strings) = {
        let mgr = world.missions.lock().expect("missions");
        let missions = mgr
            .active
            .iter()
            .map(|(&key, m)| {
                let members = m
                    .members
                    .iter()
                    .enumerate()
                    .filter_map(|(i, slot)| {
                        let mem = slot.as_ref()?;
                        let pid = mem
                            .participant
                            .as_player()
                            .map(crate::team::fnv1a)
                            .unwrap_or(0);
                        Some((i + 1, pid, mem.group))
                    })
                    .collect();
                let member_params: HashMap<usize, (i32, i32)> = m
                    .members
                    .iter()
                    .enumerate()
                    .filter_map(|(i, slot)| slot.as_ref().map(|mem| (i + 1, (mem.param1, mem.param2))))
                    .collect();
                let timers = m
                    .timers
                    .iter()
                    .flatten()
                    .map(|t| (t.timer_id, t.rest_frames))
                    .collect();
                (
                    key,
                    crate::lua_vm::MissionSnapshot {
                        mission_id: m.mission_id,
                        values: m.values.to_vec(),
                        strings: m.strings.clone(),
                        members,
                        member_params,
                        timers,
                    },
                )
            })
            .collect();
        let world_mission_values = mgr
            .world_values
            .iter()
            .map(|(&w, arr)| (w, arr.to_vec()))
            .collect();
        let world_mission_strings = mgr.world_strings.clone();
        (missions, world_mission_values, world_mission_strings)
    };
    let (battle_worlds, glb_values) = {
        let bm = world.battles.lock().expect("battles");
        (bm.worlds.clone(), bm.glb_values.clone())
    };
    let npc_positions: HashMap<u32, (i32, i32, i32)> = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter().map(|n| (n.id, (n.x, n.y, n.world))).collect()
    };
    let map_players = {
        let accounts = world.accounts.lock().expect("accounts");
        let mut maps: HashMap<i32, Vec<u32>> = HashMap::new();
        for (acct, account) in accounts.iter().filter(|(_, a)| a.active_session.is_some()) {
            if let Some(role) = &account.role {
                maps.entry(role.world).or_default().push(crate::team::fnv1a(acct));
            }
        }
        maps
    };
    crate::lua_vm::LuaWorldSnapshot {
        player_count,
        server_name,
        self_player_id,
        missions,
        world_mission_values,
        world_mission_strings,
        revive_positions: world.revive_positions.clone(),
        battle_worlds,
        glb_values,
        map_info_files: world.map_info_files.clone(),
        npc_positions,
        map_players,
    }
}

/// Runs a player's `SetDeathScript` (`OnDeath(Launcher)`) after PvP death, passing
/// `Launcher = fnv1a(killer_acct)` so `NpcIdx2PIdx(Launcher)` resolves to the killer.
pub(super) fn run_player_death_script(world: &World, victim_acct: &str, killer_acct: &str, now: u64) {
    let script = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts
            .get(victim_acct)
            .and_then(|a| a.role.as_ref())
            .map(|r| r.stats.death_script.clone())
            .unwrap_or_default()
    };
    if script.is_empty() {
        return;
    }
    let launcher = crate::team::fnv1a(killer_acct) as i64;
    if let Ok((outcome, snap)) =
        run_role_script_arg_at(world, victim_acct, &script, "OnDeath", launcher, now)
    {
        let (victim_push, other_deliveries) = {
            let mut accounts = world.accounts.lock().expect("accounts");
            let mut victim_push = String::new();
            if let Some(role) = accounts.get_mut(victim_acct).and_then(|a| a.role.as_mut()) {
                role.stats = snap.stats;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stat_dirty = true;
                for m in &outcome.messages {
                    victim_push.push_str(&format!("msg {}\n", clean_line(m)));
                }
                if let Some((w, x, y)) = outcome.warped {
                    victim_push.push_str(&format!("warp {w} {x} {y}\n"));
                }
            }
            let deliveries =
                apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
            (victim_push, deliveries)
        };
        if !victim_push.is_empty() {
            push_to_account(world, victim_acct, &victim_push);
        }
        deliver_other_script_players(world, other_deliveries);
    }
}

pub(super) fn apply_mission_and_npc_ops(
    world: &World,
    acct_name: &str,
    outcome: &crate::lua_vm::ScriptOutcome,
    now: u64,
) {
    apply_mission_and_npc_ops_depth(world, acct_name, outcome, now, 0);
}

pub(super) fn run_mission_script_hook(
    world: &World,
    world_id: i32,
    script: &str,
    func: &str,
    now: u64,
    depth: u8,
) {
    if depth >= 3 || script.is_empty() {
        return;
    }
    let mut pv = ScriptPlayerView {
        name: String::new(),
        team: Default::default(),
        world: world_id,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&world.player_tables),
    };
    let (pid_to_acct, other_views) = {
        let accounts = world.accounts.lock().expect("accounts");
        let teams = world.teams.lock().expect("teams");
        let mut pid_to_acct = HashMap::new();
        let mut other_views = HashMap::new();
        for (other_acct, acc) in accounts.iter() {
            if acc.active_session.is_none() {
                continue;
            }
            let Some(other_role) = acc.role.as_ref() else {
                continue;
            };
            let pid = crate::team::fnv1a(other_acct);
            if pid == 0 {
                continue;
            }
            let team = teams
                .team_of(other_acct)
                .map(|t| crate::lua_vm::ScriptTeamView {
                    id: t.id,
                    is_leader: t.leader == *other_acct,
                    members: t.people().iter().map(|p| crate::team::fnv1a(p)).collect(),
                })
                .unwrap_or_default();
            pid_to_acct.insert(pid, other_acct.clone());
            other_views.insert(
                pid,
                ScriptPlayerView {
                    name: other_role.name.clone(),
                    team,
                    world: other_role.world,
                    x: other_role.x,
                    y: other_role.y,
                    stats: other_role.stats.clone(),
                },
            );
        }
        (pid_to_acct, other_views)
    };
    let world_snap = build_lua_world_snapshot(world, "");
    let tong_snap = build_lua_tong_snapshot(world);
    let multi = {
        let _snap_guard = crate::lua_vm::push_world_snapshot(world_snap);
        let root = world.root.lock().expect("root");
        crate::lua_vm::api::tong::with_tong_snapshot(tong_snap, || {
            crate::lua_vm::run_script_in_subworld_multi(
                &root,
                &world.player_tables,
                &world.loaded_worlds,
                script,
                func,
                world_id,
                &[],
                0,
                &mut pv,
                other_views,
            )
        })
    };
    match multi {
        Ok(multi) => {
            apply_script_tong_side_effects(world, "", "", &multi.caller);
            let mut others = Vec::with_capacity(multi.others.len());
            for (pid, (view, out)) in multi.others {
                if let Some(other_acct) = pid_to_acct.get(&pid) {
                    others.push(OtherPlayerScriptUpdate {
                        acct: other_acct.clone(),
                        world: view.world,
                        x: view.x,
                        y: view.y,
                        stats: view.stats,
                        outcome: out,
                    });
                }
            }
            if !others.is_empty() {
                let deliveries = {
                    let mut accounts = world.accounts.lock().expect("accounts");
                    apply_other_script_players_locked(world, &mut accounts, script, others)
                };
                deliver_other_script_players(world, deliveries);
            }
            apply_mission_and_npc_ops_depth(world, "", &multi.caller, now, depth + 1);
        }
        Err(err) => {
            eprintln!("[mission hook] {script}::{func} (world={world_id}) failed: {err}");
        }
    }
}

pub(super) fn resolve_mission_acct(
    world: &World,
    player_id: u32,
    fallback_acct: &str,
) -> Option<String> {
    if player_id == 0 {
        return if fallback_acct.is_empty() {
            None
        } else {
            Some(fallback_acct.to_string())
        };
    }
    let accounts = world.accounts.lock().expect("accounts");
    accounts
        .iter()
        .find(|(acct, _)| crate::team::fnv1a(acct) == player_id)
        .map(|(acct, _)| acct.clone())
}

/// Removes `acct_name` from all active missions on `left_world` and executes `OnLeave`
/// for each mission it belonged to (matching `KNpc::ChangeWorld` at `0x0809a510`).
pub(super) fn trigger_mission_on_leave_world(
    world: &World,
    acct_name: &str,
    left_world: i32,
    now: u64,
) {
    let left_missions = world
        .missions
        .lock()
        .expect("missions")
        .remove_player_in_world(left_world, acct_name);
    if !left_missions.is_empty() {
        let pid = crate::team::fnv1a(acct_name);
        for (wid, script) in left_missions {
            run_mission_player_hook(
                world,
                wid,
                &script,
                "OnLeave",
                acct_name,
                pid,
                &[pid as i64],
                now,
                0,
            );
        }
    }
}

pub(super) fn run_mission_player_hook(
    world: &World,
    world_id: i32,
    script: &str,
    func: &str,
    target_acct: &str,
    player_id: u32,
    args: &[i64],
    now: u64,
    depth: u8,
) {
    if depth >= 3 || script.is_empty() || target_acct.is_empty() {
        return;
    }
    let effective_pid = if player_id != 0 {
        player_id
    } else {
        crate::team::fnv1a(target_acct)
    };
    let Some(mut pv) = ({
        let accounts = world.accounts.lock().expect("accounts");
        let role = accounts.get(target_acct).and_then(|a| a.role.as_ref());
        let team = {
            let teams = world.teams.lock().expect("teams");
            teams
                .team_of(target_acct)
                .map(|t| crate::lua_vm::ScriptTeamView {
                    id: t.id,
                    is_leader: t.leader == target_acct,
                    members: t.people().iter().map(|p| crate::team::fnv1a(p)).collect(),
                })
                .unwrap_or_default()
        };
        role.map(|role| ScriptPlayerView {
            name: role.name.clone(),
            team,
            world: role.world,
            x: role.x,
            y: role.y,
            stats: role.stats.clone(),
        })
    }) else {
        return;
    };
    let other_views = {
        let accounts = world.accounts.lock().expect("accounts");
        let teams = world.teams.lock().expect("teams");
        accounts.iter().filter_map(|(acct, acc)| {
            let pid = crate::team::fnv1a(acct);
            if acct == target_acct || pid == 0 || acc.active_session.is_none() {
                return None;
            }
            let role = acc.role.as_ref()?;
            let team = teams.team_of(acct).map(|t| crate::lua_vm::ScriptTeamView {
                id: t.id,
                is_leader: t.leader == *acct,
                members: t.people().iter().map(|p| crate::team::fnv1a(p)).collect(),
            }).unwrap_or_default();
            Some((pid, ScriptPlayerView {
                name: role.name.clone(), team, world: role.world, x: role.x, y: role.y,
                stats: role.stats.clone(),
            }))
        }).collect()
    };
    let world_snap = build_lua_world_snapshot(world, target_acct);
    let tong_snap = build_lua_tong_snapshot(world);
    let outcome = {
        let _snap_guard = crate::lua_vm::push_world_snapshot(world_snap);
        let root = world.root.lock().expect("root");
        crate::lua_vm::api::tong::with_tong_snapshot(tong_snap, || {
            crate::lua_vm::run_script_in_subworld_multi(
                &root,
                &world.player_tables,
                &world.loaded_worlds,
                script,
                func,
                world_id,
                args,
                effective_pid,
                &mut pv,
                other_views,
            )
        })
    };
    if let Ok(multi) = outcome {
        let out = multi.caller;
        let others = multi.others.into_iter().filter_map(|(pid, (view, outcome))| {
            let acct = {
                let accounts = world.accounts.lock().expect("accounts");
                accounts.keys().find(|a| crate::team::fnv1a(a) == pid).cloned()
            }?;
            Some(OtherPlayerScriptUpdate {
                acct, world: view.world, x: view.x, y: view.y, stats: view.stats, outcome,
            })
        }).collect();
        let deliveries = {
            let mut accounts = world.accounts.lock().expect("accounts");
            apply_other_script_players_locked(world, &mut accounts, script, others)
        };
        deliver_other_script_players(world, deliveries);
        if out.leave_team {
            crate::team::leave_party(world, target_acct);
        }
        apply_script_tong_side_effects(world, target_acct, &pv.name, &out);
        let (push, left_world) = {
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(target_acct).and_then(|a| a.role.as_mut()) else {
                return;
            };
            let prev_world = role.world;
            let prev_fight = role.stats.fight_state;
            role.world = pv.world;
            role.x = pv.x;
            role.y = pv.y;
            role.stats = pv.stats;
            if !out.fight_state_set {
                let _ = sync_world_transition_fight_state(
                    &world.safe_zones,
                    prev_world,
                    prev_fight,
                    role,
                );
            }
            let mut push = String::new();
            emit_script_outcome_inner(
                script.to_string(),
                out.clone(),
                role,
                &world.player_tables,
                &world.root,
                &world.modules,
                &world.item_catalog,
                &world.next_uid,
                false,
                &mut push,
            );
            let left_world = if prev_world != role.world {
                world.modules.on_map_change(world, &mut accounts, target_acct);
                Some(prev_world)
            } else {
                None
            };
            (push, left_world)
        };
        if !push.is_empty() {
            push_to_account(world, target_acct, &push);
        }
        apply_mission_and_npc_ops_depth(world, target_acct, &out, now, depth + 1);
        if let Some(lw) = left_world {
            if depth + 1 < 3 {
                trigger_mission_on_leave_world(world, target_acct, lw, now);
            }
        }
    } else if let Err(err) = outcome {
        eprintln!("[mission player hook] {script}::{func} (world={world_id}) failed: {err}");
    }
}

pub(super) fn apply_mission_and_npc_ops_depth(
    world: &World,
    acct_name: &str,
    outcome: &crate::lua_vm::ScriptOutcome,
    now: u64,
    depth: u8,
) {
    if !outcome.broadcasts.is_empty() {
        broadcast_script_ops(world, &outcome.broadcasts);
    }

    // Apply `KBattle` and `GlbValue` mutations BEFORE deferred mission hooks
    // (`InitMission`, `RunMission`, `JoinMission`) so hooks immediately see
    // values set by `battlemain.lua` (`GAME_LEVEL`, `GAME_MAPID`, `GAME_KEY`, etc.).
    if !outcome.battle_ops.is_empty() {
        let mut bm = world.battles.lock().expect("battles");
        for op in &outcome.battle_ops {
            match op {
                crate::lua_vm::BattleOp::SetType2Task { world_id, data_type, task_id } => {
                    bm.world_mut(*world_id).set_type2task(*data_type, *task_id);
                }
                crate::lua_vm::BattleOp::SetGameData { world_id, data_type, val } => {
                    bm.world_mut(*world_id).set_game_data(*data_type, *val);
                }
                crate::lua_vm::BattleOp::SetTypeBonus { world_id, data_type, camp, bonus } => {
                    bm.world_mut(*world_id).set_type_bonus(*data_type, *camp, *bonus);
                }
                crate::lua_vm::BattleOp::SetBattleName { world_id, name } => {
                    bm.world_mut(*world_id).set_battle_name(name);
                }
                crate::lua_vm::BattleOp::SetMissionName { world_id, name } => {
                    bm.world_mut(*world_id).mission_name = name.clone();
                }
                crate::lua_vm::BattleOp::SetMissionDesc { world_id, desc } => {
                    bm.world_mut(*world_id).mission_desc = desc.clone();
                }
                crate::lua_vm::BattleOp::SetRestTime { world_id, sec } => {
                    bm.world_mut(*world_id).rest_time = *sec;
                }
                crate::lua_vm::BattleOp::SetView { world_id, data_type } => {
                    bm.world_mut(*world_id).set_view(*data_type);
                }
                crate::lua_vm::BattleOp::SortLadder { world_id, entry } => {
                    bm.world_mut(*world_id).sort_ladder(entry.clone());
                }
                crate::lua_vm::BattleOp::LeaveBattle { world_id, name } => {
                    bm.world_mut(*world_id).remove_from_ladder(name);
                }
                crate::lua_vm::BattleOp::UpdateMemberCount { world_id, camp1, camp2 } => {
                    bm.world_mut(*world_id).member_counts = [camp1 + camp2, *camp1, *camp2];
                }
                crate::lua_vm::BattleOp::ReportResult { world_id, win_camp } => {
                    bm.world_mut(*world_id).last_result = *win_camp;
                }
                crate::lua_vm::BattleOp::SetGlbValue { id, val } => {
                    bm.set_glb(*id, *val);
                }
            }
        }
    }

    if !outcome.map_ops.is_empty() {
        for op in &outcome.map_ops {
            match op {
                crate::lua_vm::MapOp::AddTrap {
                    world_id,
                    mps_x,
                    mps_y,
                    script_id,
                    script_path,
                } => {
                    let gx = mps_x.div_euclid(32);
                    let gy = mps_y.div_euclid(32);
                    world
                        .dynamic_traps
                        .lock()
                        .expect("dynamic_traps")
                        .insert((*world_id, gx, gy), *script_id);
                    if let Some(p) = script_path {
                        world
                            .dynamic_trap_scripts
                            .lock()
                            .expect("dynamic_trap_scripts")
                            .insert(*script_id, p.clone());
                    }
                }
                crate::lua_vm::MapOp::ClearTraps { world_id } => {
                    world
                        .cleared_trap_worlds
                        .lock()
                        .expect("cleared_trap_worlds")
                        .insert(*world_id);
                    world
                        .dynamic_traps
                        .lock()
                        .expect("dynamic_traps")
                        .retain(|(w, _, _), _| *w != *world_id);
                }
                crate::lua_vm::MapOp::ClearObjs { world_id } => {
                    world
                        .ground_items
                        .lock()
                        .expect("ground_items")
                        .retain(|g| g.world != *world_id);
                }
                crate::lua_vm::MapOp::ClearNpcs { world_id } => {
                    world
                        .npcs
                        .lock()
                        .expect("npcs")
                        .retain(|n| n.world != *world_id);
                }
            }
        }
    }

    if !outcome.mission_ops.is_empty() {
        let mut player_hooks: Vec<(i32, String, &'static str, String, u32, Vec<i64>)> = Vec::new();
        let mut msgs: Vec<(String, String)> = Vec::new();
        for op in &outcome.mission_ops {
            match op {
                crate::lua_vm::MissionOp::Open { world_id, mission_id } => {
                    let init_script = {
                        let mut mgr = world.missions.lock().expect("missions");
                        if mgr.open(*world_id, *mission_id) {
                            mgr.mission_scripts.get(mission_id).cloned()
                        } else {
                            None
                        }
                    };
                    if let Some(script) = init_script {
                        run_mission_script_hook(world, *world_id, &script, "InitMission", now, depth);
                    }
                }
                crate::lua_vm::MissionOp::Close { world_id, mission_id } => {
                    let (exists, end_script) = {
                        let mgr = world.missions.lock().expect("missions");
                        (
                            mgr.get(*world_id, *mission_id).is_some(),
                            mgr.mission_scripts.get(mission_id).cloned(),
                        )
                    };
                    if exists {
                        if let Some(script) = end_script {
                            run_mission_script_hook(world, *world_id, &script, "EndMission", now, depth);
                        }
                        world.missions.lock().expect("missions").close(*world_id, *mission_id);
                    }
                }
                crate::lua_vm::MissionOp::Run { world_id, mission_id } => {
                    let run_script = {
                        let mgr = world.missions.lock().expect("missions");
                        if mgr.get(*world_id, *mission_id).is_some() {
                            mgr.mission_scripts.get(mission_id).cloned()
                        } else {
                            None
                        }
                    };
                    if let Some(script) = run_script {
                        run_mission_script_hook(world, *world_id, &script, "RunMission", now, depth);
                    }
                }
                other => {
                    let mut mgr = world.missions.lock().expect("missions");
                    match other {
                        crate::lua_vm::MissionOp::StartTimer {
                            world_id,
                            mission_id,
                            timer_id,
                            interval_frames,
                        } => {
                            if let Some(m) = mgr.get_mut(*world_id, *mission_id) {
                                m.start_timer(*timer_id, *interval_frames);
                            }
                        }
                        crate::lua_vm::MissionOp::StopTimer {
                            world_id,
                            mission_id,
                            timer_id,
                        } => {
                            if let Some(m) = mgr.get_mut(*world_id, *mission_id) {
                                m.stop_timer(*timer_id);
                            }
                        }
                        crate::lua_vm::MissionOp::SetV {
                            world_id,
                            mission_id,
                            idx,
                            val,
                        } => {
                            mgr.set_world_value(*world_id, *idx, *val);
                            let key = if *mission_id > 0 {
                                Some((*world_id, *mission_id))
                            } else {
                                mgr.active.keys().find(|(w, _)| w == world_id).copied()
                            };
                            if let Some(k) = key {
                                if let Some(m) = mgr.active.get_mut(&k) {
                                    m.set_value(*idx, *val);
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::SetS {
                            world_id,
                            mission_id,
                            idx,
                            val,
                        } => {
                            mgr.set_world_string(*world_id, *idx, val.clone());
                            if *mission_id > 0 {
                                if let Some(m) = mgr.active.get_mut(&(*world_id, *mission_id)) {
                                    m.set_string(*idx, val.clone());
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::AddPlayer {
                            world_id,
                            mission_id,
                            player_id,
                            group,
                        } => {
                            if let Some(target) = resolve_mission_acct(world, *player_id, acct_name) {
                                if let Some(m) = mgr.get_mut(*world_id, *mission_id) {
                                    m.add_member(
                                        crate::mission::ParticipantId::Player(target),
                                        *group,
                                        now,
                                    );
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::DelPlayer {
                            world_id,
                            mission_id,
                            player_id,
                            group: _,
                        } => {
                            if let Some(target) = resolve_mission_acct(world, *player_id, acct_name) {
                                let removed = mgr
                                    .get_mut(*world_id, *mission_id)
                                    .map(|m| {
                                        m.remove_member(&crate::mission::ParticipantId::Player(
                                            target.clone(),
                                        ))
                                    })
                                    .unwrap_or(false);
                                if removed {
                                    if let Some(script) = mgr.mission_scripts.get(mission_id).cloned() {
                                        let pid = if *player_id != 0 {
                                            *player_id
                                        } else {
                                            crate::team::fnv1a(&target)
                                        };
                                        player_hooks.push((
                                            *world_id,
                                            script,
                                            "OnLeave",
                                            target,
                                            pid,
                                            vec![pid as i64],
                                        ));
                                    }
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::Join {
                            world_id,
                            mission_id,
                            player_id,
                            group,
                        } => {
                            if let Some(target) = resolve_mission_acct(world, *player_id, acct_name) {
                                if let Some(script) = mgr.mission_scripts.get(mission_id).cloned() {
                                    let pid = if *player_id != 0 {
                                        *player_id
                                    } else {
                                        crate::team::fnv1a(&target)
                                    };
                                    player_hooks.push((
                                        *world_id,
                                        script,
                                        "JoinMission",
                                        target,
                                        pid,
                                        vec![pid as i64, *group as i64],
                                    ));
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::MsgAll {
                            world_id,
                            mission_id,
                            msg,
                        } => {
                            if let Some(m) = mgr.get(*world_id, *mission_id) {
                                for p in m.members_in_group(0) {
                                    if let Some(a) = p.as_player() {
                                        msgs.push((a.to_string(), format!("msg {msg}\n")));
                                    }
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::MsgGroup {
                            world_id,
                            mission_id,
                            group,
                            msg,
                        } => {
                            if let Some(m) = mgr.get(*world_id, *mission_id) {
                                for p in m.members_in_group(*group) {
                                    if let Some(a) = p.as_player() {
                                        msgs.push((a.to_string(), format!("msg {msg}\n")));
                                    }
                                }
                            }
                        }
                        crate::lua_vm::MissionOp::MsgPlayer {
                            world_id: _,
                            mission_id: _,
                            player_id,
                            msg,
                        } => {
                            if let Some(target) = resolve_mission_acct(world, *player_id, acct_name) {
                                msgs.push((target, format!("msg {msg}\n")));
                            }
                        }
                        crate::lua_vm::MissionOp::SetParam {
                            world_id,
                            mission_id,
                            msd_idx,
                            param_idx,
                            val,
                        } => {
                            if let Some(m) = mgr.get_mut(*world_id, *mission_id) {
                                m.set_param(*msd_idx, *param_idx, *val);
                            }
                        }
                        crate::lua_vm::MissionOp::Open { .. }
                        | crate::lua_vm::MissionOp::Close { .. }
                        | crate::lua_vm::MissionOp::Run { .. } => {}
                    }
                }
            }
        }
        for (target, line) in msgs {
            push_to_account(world, &target, &line);
        }
        for (wid, script, func, target_acct, pid, args) in player_hooks {
            run_mission_player_hook(world, wid, &script, func, &target_acct, pid, &args, now, depth);
        }
    }

    if !outcome.npc_ops.is_empty() {
        let player_luck = world
            .accounts
            .lock()
            .expect("accounts")
            .get(acct_name)
            .and_then(|a| a.role.as_ref())
            .map(|r| r.stats.lucky())
            .unwrap_or(0);
        let mut remaining_script_news = outcome.global_news_count();
        let mut missing_boss_spawns: Vec<(i32, String)> = Vec::new();
        let mut pending_id_map: HashMap<u32, u32> = HashMap::new();
        let mut npcs = world.npcs.lock().expect("npcs");
        for op in &outcome.npc_ops {
            let resolve_npc_id = |id: u32, map: &HashMap<u32, u32>| map.get(&id).copied().unwrap_or(id);
            match op {
                crate::lua_vm::NpcOp::Del { npc_id } => {
                    let real_id = resolve_npc_id(*npc_id, &pending_id_map);
                    npcs.retain(|n| n.id != real_id);
                }
                crate::lua_vm::NpcOp::RevivalAll { world_id } => {
                    for n in npcs.iter_mut() {
                        if n.world == *world_id && n.state.is_dead() {
                            n.hp = n.hp_max;
                            n.x = n.spawn_x;
                            n.y = n.spawn_y;
                            n.state = NpcState::Stand;
                            n.aggro = None;
                        }
                    }
                }
                crate::lua_vm::NpcOp::SetCurCamp { npc_id, camp } => {
                    let real_id = resolve_npc_id(*npc_id, &pending_id_map);
                    if let Some(n) = npcs.iter_mut().find(|n| n.id == real_id) {
                        n.cur_camp = Some(*camp);
                    }
                }
                crate::lua_vm::NpcOp::SetScript { npc_id, script }
                | crate::lua_vm::NpcOp::SetDeathScript { npc_id, script } => {
                    let real_id = resolve_npc_id(*npc_id, &pending_id_map);
                    if let Some(n) = npcs.iter_mut().find(|n| n.id == real_id) {
                        n.script = script.clone();
                    }
                }
                crate::lua_vm::NpcOp::Hide { world_id, name, frames } => {
                    for n in npcs.iter_mut() {
                        if n.world == *world_id && n.name == *name {
                            if *frames == 0 {
                                n.state = NpcState::Stand;
                            } else {
                                n.state = NpcState::Dead {
                                    death_tick: now.saturating_sub(46),
                                    revive_at: now.saturating_add(*frames),
                                };
                                n.aggro = None;
                            }
                        }
                    }
                }
                crate::lua_vm::NpcOp::SetParam { npc_id, idx, val } => {
                    if *npc_id > 0 && (1..=10).contains(idx) {
                        world
                            .npc_script_params
                            .lock()
                            .expect("npc_script_params")
                            .entry(*npc_id as u32)
                            .or_insert([0; 11])[*idx as usize] = *val;
                    }
                }
                crate::lua_vm::NpcOp::DropItem { world_id, x, y, genre, detail, particular, level, series } => {
                    let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                    if let Some(item) = world.item_catalog.make_lua_item(*genre, *detail, *particular, *level, *series, uid) {
                        let mut ground = crate::item::GroundItem {
                            id: uid,
                            world: *world_id,
                            x: *x,
                            y: *y,
                            spawned_tick: now,
                            owner: None,
                            belong_until: now,
                            life_ticks: crate::item::DEFAULT_GROUND_LIFE_TICKS,
                            kind: crate::item::GroundKind::Item(item),
                        };
                        ground.life_ticks = world.item_catalog.obj_lifetime(ground.obj_idx());
                        drop(npcs);
                        world.ground_items.lock().expect("ground_items").push(ground);
                        npcs = world.npcs.lock().expect("npcs");
                    }
                }
                crate::lua_vm::NpcOp::DropRateItem {
                    npc_index,
                    count,
                    file,
                    ignore_lucky,
                    level,
                    series,
                } => {
                    if *npc_index > 0 && *count > 0 && !file.is_empty() {
                        if let Some((nw, nx, ny, nlevel, nseries)) = npcs
                            .iter()
                            .find(|n| n.id == *npc_index as u32)
                            .map(|n| (n.world, n.x, n.y, n.level, n.series))
                        {
                            let df = Some(file.as_str());
                            let rolls = (*count).clamp(0, 32) as u64;
                            let belong_until = now.saturating_add(crate::item::OBJ_BELONG_TIME_TICKS);
                            let base_seed = now ^ ((*npc_index as u64) << 16) ^ (nx as u64);
                            let luck = if *ignore_lucky { 0 } else { player_luck };
                            let eff_level = if *level > 0 { *level } else { nlevel as i32 };
                            let eff_series = if (0..=4).contains(series) {
                                *series as u8
                            } else {
                                nseries
                            };
                            let mut to_spawn = Vec::new();
                            for i in 0..rolls {
                                let iter_seed =
                                    base_seed.wrapping_add(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                                let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                                if let Some(item) = world
                                    .item_catalog
                                    .roll_equip_drop_for_world_with_luck_and_series(
                                        nw,
                                        df,
                                        eff_level as i16,
                                        eff_series,
                                        luck,
                                        uid,
                                        iter_seed,
                                    )
                                {
                                    let scatter_angle = (i as f64) * 2.399963229728653;
                                    let scatter_r = if i == 0 {
                                        0.0
                                    } else {
                                        24.0 + ((i % 3) as f64) * 14.0
                                    };
                                    let gx = nx + (scatter_r * scatter_angle.cos()) as i32;
                                    let gy = ny + (scatter_r * scatter_angle.sin()) as i32;
                                    let mut g = crate::item::GroundItem {
                                        id: uid,
                                        world: nw,
                                        x: gx,
                                        y: gy,
                                        spawned_tick: now,
                                        owner: (!acct_name.is_empty())
                                            .then(|| acct_name.to_string()),
                                        belong_until,
                                        life_ticks: crate::item::DEFAULT_GROUND_LIFE_TICKS,
                                        kind: crate::item::GroundKind::Item(item),
                                    };
                                    g.life_ticks = world.item_catalog.obj_lifetime(g.obj_idx());
                                    to_spawn.push(g);
                                }
                            }
                            if !to_spawn.is_empty() {
                                // Release `npcs` before locking `ground_items` (strict lock order).
                                drop(npcs);
                                world.ground_items.lock().expect("ground_items").extend(to_spawn);
                                npcs = world.npcs.lock().expect("npcs");
                            }
                        }
                    }
                }
                crate::lua_vm::NpcOp::Add {
                    pending_id,
                    template_id,
                    level,
                    series,
                    world_id,
                    mps_x,
                    mps_y,
                    no_revive,
                    is_boss,
                    name,
                } => {
                    let lv = (*level).clamp(1, i16::MAX as i32) as i16;
                    let elite = if *is_boss != 0 { 1 } else { 0 };
                    // Release `npcs` before locking `world.root` (avoid holding two locks).
                    drop(npcs);
                    let from_tpl = {
                        let root = world.root.lock().expect("root");
                        let mut built = crate::combat::build_npc_from_template(
                            &root,
                            &world.npc_templates,
                            0,
                            *world_id,
                            *template_id,
                            lv,
                            *mps_x,
                            *mps_y,
                            name.clone(),
                            elite,
                        );
                        if let Some(ref mut n) = built {
                            if n.kind == 0 {
                                crate::combat::apply_npc_passive_skill(
                                    n,
                                    &root,
                                    &world.player_tables,
                                );
                            }
                        }
                        built
                    };
                    npcs = world.npcs.lock().expect("npcs");
                    let next_id = npcs.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1);
                    if *pending_id > 0 {
                        pending_id_map.insert(*pending_id, next_id);
                    }
                    let fallback_name = if name.is_empty() {
                        npcs.iter()
                            .find(|n| n.template == *template_id && !n.base_name.is_empty())
                            .map(|n| n.base_name.clone())
                    } else {
                        None
                    };
                    // Prefer `world.npc_templates` (`KNpcSet::Add` `0x080b5a50`, `LuaAddNpc`
                    // `0x0813cf70`, `LuaAddNpcEx` `0x0812b900`). Never clone a `kind != 0`
                    // dialogue NPC into a combat spawn (that leaked `kind = 3`, `hp = 100`,
                    // and its dialogue script).
                    let mut spawned = from_tpl
                        .or_else(|| {
                            npcs.iter()
                                .find(|n| n.template == *template_id && n.kind == 0)
                                .cloned()
                        })
                        .unwrap_or_else(|| NpcInstance {
                            id: next_id,
                            world: *world_id,
                            template: *template_id,
                            name: name.clone(),
                            base_name: name.clone(),
                            script: String::new(),
                            kind: 0,
                            level: lv,
                            elite,
                            can_be_gold: false,
                            gold_type: None,
                            series: 0,
                            treasure: 0,
                            base_treasure: 0,
                            cur_frame: 0,
                            spawn_x: *mps_x,
                            spawn_y: *mps_y,
                            x: *mps_x,
                            y: *mps_y,
                            hp: (lv as i32).saturating_mul(100).max(100),
                            hp_max: (lv as i32).saturating_mul(100).max(100),
                            exp: (lv as i32).saturating_mul(10),
                            ar: 100,
                            def: 20,
                            min_dmg: 10,
                            max_dmg: 20,
                            walk_speed: 6,
                            run_speed: 10,
                            attack_frame: 18,
                            cast_frame: 20,
                            ai_mode: 1,
                            ai_params: [0; 9],
                            ai_max_time: 25,
                            vision_radius: 256,
                            active_radius: 512,
                            current_active_radius: 512,
                            skills: [(0, 0); 4],
                            aura_skill: (0, 0),
                            passive_skill: (0, 0),
                            base_elem_damage: crate::combat::NpcBaseElemDamage::default(),
                            phys_res: 0,
                            fire_res: 0,
                            cold_res: 0,
                            light_res: 0,
                            poison_res: 0,
                            phys_res_max: 0,
                            fire_res_max: 0,
                            cold_res_max: 0,
                            light_res_max: 0,
                            poison_res_max: 0,
                            fatally_strike_res: 0,
                            life_replenish: 0,
                            hit_recover: 0,
                            hurt_frame: 10,
                            base_hp_max: (lv as i32).saturating_mul(100).max(100),
                            base_exp: (lv as i32).saturating_mul(10),
                            base_ar: 100,
                            base_def: 20,
                            base_min_dmg: 10,
                            base_max_dmg: 20,
                            base_walk_speed: 6,
                            base_has_drops: false,
                            base_phys_res: 0,
                            base_fire_res: 0,
                            base_cold_res: 0,
                            base_light_res: 0,
                            base_poison_res: 0,
                            base_phys_res_max: 0,
                            base_fire_res_max: 0,
                            base_cold_res_max: 0,
                            base_light_res_max: 0,
                            base_poison_res_max: 0,
                            base_life_replenish: 0,
                            revive_ticks: 0,
                            has_drops: false,
                            drop_rate_file: String::new(),
                            state: NpcState::Stand,
                            aggro: None,
                            next_attack_tick: 0,
                            patrol_target: None,
                            next_patrol_tick: now + 18,
                            next_ai_tick: 0,
                            patrol_is_chase: false,
                            status: crate::combat::CombatStatus {
                                poison_interval: 10,
                                ..Default::default()
                            },
                            cur_camp: None,
                            death_calc_exp: Default::default(),
                        });
                    spawned.id = next_id;
                    spawned.world = *world_id;
                    spawned.template = *template_id;
                    spawned.level = lv;
                    spawned.script.clear();
                    if (0..=4).contains(series) {
                        spawned.series = *series as u8;
                    }
                    if *no_revive {
                        spawned.revive_ticks = 0;
                    }
                    if !name.is_empty() {
                        spawned.name = name.clone();
                        spawned.base_name = name.clone();
                    } else if spawned.name.is_empty() {
                        if let Some(fb) = fallback_name {
                            spawned.name = fb.clone();
                            spawned.base_name = fb;
                        }
                    }
                    spawned.spawn_x = *mps_x;
                    spawned.spawn_y = *mps_y;
                    spawned.x = *mps_x;
                    spawned.y = *mps_y;
                    spawned.hp = spawned.hp_max;
                    spawned.state = NpcState::Stand;
                    spawned.aggro = None;
                    spawned.elite = elite;
                    if spawned.status.poison_interval == 0 {
                        spawned.status.poison_interval = 10;
                    }
                    spawned.next_patrol_tick = now + 18;
                    if *is_boss != 0 {
                        if remaining_script_news > 0 {
                            remaining_script_news -= 1;
                        } else {
                            missing_boss_spawns.push((*world_id, spawned.name.clone()));
                        }
                    }
                    npcs.push(spawned);
                }
            }
        }
        drop(npcs);
        if !pending_id_map.is_empty() {
            // Remap temporary `AddNpc` pending IDs stored in `SetMissionV` during the same
            // script call (e.g. `mission.lua:InitMission` storing `nNpcId` in `MissionV(2)`
            // so `EndMission` can later `DelNpc(GetMissionV(2))`).
            let mut mgr = world.missions.lock().expect("missions");
            for arr in mgr.world_values.values_mut() {
                for slot in arr.iter_mut() {
                    if *slot > 0 {
                        if let Some(&real_id) = pending_id_map.get(&(*slot as u32)) {
                            *slot = real_id as i32;
                        }
                    }
                }
            }
            for m in mgr.active.values_mut() {
                for slot in m.values.iter_mut() {
                    if *slot > 0 {
                        if let Some(&real_id) = pending_id_map.get(&(*slot as u32)) {
                            *slot = real_id as i32;
                        }
                    }
                }
            }
        }
        for (wid, boss_name) in missing_boss_spawns {
            let msg = boss_spawn_news_msg(world, wid, &boss_name);
            broadcast_global_news(world, &msg);
        }
    }
}

pub(super) fn tick_player_timers_and_missions(world: &World, now: u64) {
    // 1. Advance player `KTimerTaskFun` timers (18 FPS).
    let mut fired_players: Vec<(String, u32)> = Vec::new();
    {
        let mut accounts = world.accounts.lock().expect("accounts");
        for (acct, acc) in accounts.iter_mut() {
            let Some(role) = acc.role.as_mut() else {
                continue;
            };
            if role.stats.timer_task_id == 0 || role.stats.timer_rest_frames == 0 {
                continue;
            }
            role.stats.timer_rest_frames -= 1;
            if role.stats.timer_rest_frames == 0 {
                fired_players.push((acct.clone(), role.stats.timer_task_id));
            }
        }
    }
    for (acct, timer_id) in fired_players {
        let script_opt = {
            let mgr = world.missions.lock().expect("missions");
            mgr.timer_scripts.get(&timer_id).cloned()
        };
        let Some(script) = script_opt else {
            continue;
        };
        if let Ok((outcome, snap)) = run_role_script_arg_at(world, &acct, &script, "OnTimer", 0, now) {
            let mut pushes: Vec<String> = Vec::new();
            let other_deliveries = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let mut map_changed = false;
                if let Some(role) = accounts.get_mut(&acct).and_then(|a| a.role.as_mut()) {
                    map_changed = role.world != snap.world;
                    role.stats = snap.stats;
                    role.world = snap.world;
                    role.x = snap.x;
                    role.y = snap.y;
                    role.stat_dirty = true;
                    for msg in &outcome.messages {
                        pushes.push(format!("msg {msg}\n"));
                    }
                    pushes.push(role.stats.stat_line(&world.player_tables));
                }
                if map_changed {
                    world.modules.on_map_change(world, &mut accounts, &acct);
                }
                apply_other_script_players_locked(world, &mut accounts, &script, snap.others)
            };
            for line in pushes {
                push_to_account(world, &acct, &line);
            }
            deliver_other_script_players(world, other_deliveries);
        }
    }

    // 2. Advance mission timers (up to 3 per mission).
    let fired_missions = {
        let mut mgr = world.missions.lock().expect("missions");
        mgr.tick()
    };
    for fire in fired_missions {
        let script_opt = {
            let mgr = world.missions.lock().expect("missions");
            mgr.timer_scripts.get(&fire.timer_id).cloned()
        };
        let Some(script) = script_opt else {
            continue;
        };
        run_mission_script_hook(world, fire.world_id, &script, "OnTimer", now, 0);
    }

    // 3. Advance wall-clock `systemtimetask.txt` scheduler (`InitSystemTimeTask`, `g_GetNextSystemTimeTask`).
    let unix_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    tick_system_time_tasks(world, now, unix_secs);
}

pub(super) fn tick_system_time_tasks(world: &World, now: u64, unix_secs: u64) {
    let due = {
        let mut mgr = world.missions.lock().expect("missions");
        mgr.take_due_system_time_tasks(unix_secs)
    };
    run_due_system_time_tasks(world, now, due);
}

#[cfg(test)]
pub(super) fn tick_system_time_tasks_at(
    world: &World,
    now: u64,
    day_key: u64,
    hour: u8,
    min: u8,
) {
    let due = {
        let mut mgr = world.missions.lock().expect("missions");
        mgr.take_due_system_time_tasks_at(day_key, hour, min)
    };
    run_due_system_time_tasks(world, now, due);
}

fn run_due_system_time_tasks(world: &World, now: u64, due: Vec<String>) {
    for script in due {
        let func = if script.to_ascii_lowercase().ends_with("fldmap_boat1.lua") {
            "fenglingdu_main"
        } else {
            "main"
        };
        run_mission_script_hook(world, 0, &script, func, now, 0);
    }
}

pub(super) struct OtherPlayerScriptUpdate {
    pub(super) acct: String,
    pub(super) world: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) stats: CharacterStats,
    pub(super) outcome: ScriptOutcome,
}

pub(super) struct RoleSnapshot {
    pub(super) world: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) stats: CharacterStats,
    pub(super) others: Vec<OtherPlayerScriptUpdate>,
}

pub(super) fn compute_jump_pos(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    traps: &impl Lookup<CellKey, u32>,
    toggle_gate_tids: &HashSet<u32>,
    world_id: i32,
    x0: i32,
    y0: i32,
    tx: i32,
    ty: i32,
) -> Option<(i32, i32)> {
    const MAX_DIST: f64 = 400.0;
    const JUMP_STEP: f64 = 12.0;

    let dx = (tx - x0) as f64;
    let dy = (ty - y0) as f64;
    let raw_dist = (dx * dx + dy * dy).sqrt();
    if raw_dist < 16.0 {
        return None;
    }
    let steps = (raw_dist.min(MAX_DIST) / JUMP_STEP).floor() as i32;
    if steps < 1 {
        return None;
    }
    let ux = dx / raw_dist;
    let uy = dy / raw_dist;
    let mut last_valid = None;

    for i in 1..=steps {
        let sx = x0 + (ux * JUMP_STEP * i as f64).round() as i32;
        let sy = y0 + (uy * JUMP_STEP * i as f64).round() as i32;
        let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(sx, sy);
        let Some(grid) = obstacles.get(&(world_id, rx, ry)) else {
            break;
        };
        if traps
            .get(&(world_id, sx.div_euclid(32), sy.div_euclid(32)))
            .is_some_and(|tid| !toggle_gate_tids.contains(tid))
        {
            break;
        }
        match jx_data::obstacle_kind_at(grid, cell, dx, dy) {
            jx_data::OBSTACLE_NULL => last_valid = Some((sx, sy)),
            jx_data::OBSTACLE_NORMAL | jx_data::OBSTACLE_FLY => break,
            _ => {} // OBSTACLE_JUMP | OBSTACLE_JUMP_FLY: leap over
        }
    }

    last_valid.filter(|&(lx, ly)| scene_dist(x0, y0, lx, ly) >= 16.0)
}

/// Computes landing position and travel frames for `DoRunAttack` (`0x0809b9c0`) / `OnRun` (`0x0809b4d0`).
/// Unlike `compute_jump_pos`, run-attack obeys ground collision: any non-null obstacle (including
/// `OBSTACLE_JUMP` and `OBSTACLE_JUMP_FLY`) and closed traps stop the character.
pub(super) fn compute_run_attack_pos(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    traps: &impl Lookup<CellKey, u32>,
    toggle_gate_tids: &HashSet<u32>,
    world_id: i32,
    x0: i32,
    y0: i32,
    tx: i32,
    ty: i32,
    max_dist: f64,
    speed_per_frame: i32,
) -> ((i32, i32), u64) {
    compute_run_attack_pos_with_margin(
        obstacles,
        traps,
        toggle_gate_tids,
        world_id,
        x0,
        y0,
        tx,
        ty,
        max_dist,
        speed_per_frame,
        48.0,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compute_run_attack_pos_with_margin(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    traps: &impl Lookup<CellKey, u32>,
    toggle_gate_tids: &HashSet<u32>,
    world_id: i32,
    x0: i32,
    y0: i32,
    tx: i32,
    ty: i32,
    max_dist: f64,
    speed_per_frame: i32,
    stop_short: f64,
) -> ((i32, i32), u64) {
    let dx = (tx - x0) as f64;
    let dy = (ty - y0) as f64;
    let raw_dist = (dx * dx + dy * dy).sqrt();
    if raw_dist <= stop_short.max(1.0) || max_dist <= 0.0 {
        return ((x0, y0), 0);
    }
    let target_dist = (raw_dist - stop_short).min(max_dist);
    let speed = speed_per_frame.max(1) as f64;
    let step_len = speed.min(12.0);
    let steps = (target_dist / step_len).floor() as i32;
    let ux = dx / raw_dist;
    let uy = dy / raw_dist;
    let mut last_valid = (x0, y0);
    for i in 1..=steps {
        let sx = x0 + (ux * step_len * i as f64).round() as i32;
        let sy = y0 + (uy * step_len * i as f64).round() as i32;
        let ((rx, ry), cell, ox, oy) = jx_data::locate_with_offset(sx, sy);
        let Some(grid) = obstacles.get(&(world_id, rx, ry)) else {
            break;
        };
        if traps
            .get(&(world_id, sx.div_euclid(32), sy.div_euclid(32)))
            .is_some_and(|tid| !toggle_gate_tids.contains(tid))
        {
            break;
        }
        if jx_data::obstacle_kind_at(grid, cell, ox, oy) != jx_data::OBSTACLE_NULL {
            break;
        }
        last_valid = (sx, sy);
    }
    let traveled = scene_dist(x0, y0, last_valid.0, last_valid.1);
    let frames = if traveled > 0.0 {
        (traveled / speed).ceil() as u64
    } else {
        0
    };
    (last_valid, frames)
}

/// Computes `(aim_x, aim_y)` for `PendingMeleeStrike` after a free ground-cast
/// `DoRunAttack` (`0x0809b9c0` / `0x0809b880`, e.g. skill 40 Đoạn Hồn Thích).
///
/// - Clicked right on the caster's position (`tx == cx && ty == cy`): keep facing direction
///   `point_ahead(lx, ly, cdir, 64.0)`.
/// - Reached `(tx, ty)` or stopped within one dash step (`rem_dist < min(run_speed, 12.0) + 0.5`,
///   where `+0.5` absorbs integer rounding on diagonals): project `1024 px` ahead from `(lx, ly)`
///   along `(tx - cx, ty - cy)` so short remainders neither skew diagonal angles nor reverse
///   direction if the player keeps walking before `tick_pending_melee` fires.
/// - Stopped early due to an obstacle or exceeding `skill_attackradius`: keep `(tx, ty)`
///   directly (`m_DesX / m_DesY` in `KNpc::OnRunAttack`).
pub(super) fn compute_run_attack_ground_aim(
    cx: i32,
    cy: i32,
    lx: i32,
    ly: i32,
    tx: i32,
    ty: i32,
    cdir: u8,
    run_speed: i32,
) -> (i32, i32) {
    let dx = (tx - cx) as f64;
    let dy = (ty - cy) as f64;
    let click_dist = dx.hypot(dy);
    if click_dist < 1.0 {
        return point_ahead(lx, ly, cdir, 64.0);
    }
    let step_len = (run_speed.max(1) as f64).min(12.0);
    let rem_dist = scene_dist(lx, ly, tx, ty);
    if rem_dist < step_len + 0.5 {
        const PROJECT_DIST: f64 = 1024.0;
        let ux = dx / click_dist;
        let uy = dy / click_dist;
        (
            lx + (ux * PROJECT_DIST).round() as i32,
            ly + (uy * PROJECT_DIST).round() as i32,
        )
    } else {
        (tx, ty)
    }
}

pub(super) fn is_walkable_pos(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    world_id: i32,
    x: i32,
    y: i32,
) -> bool {
    let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(x, y);
    obstacles
        .get(&(world_id, rx, ry))
        .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy))
}

pub(super) const MIN_OUTDOOR_OPEN_CELLS: usize = 64;

/// Checks that `(x, y)` is walkable and connected to at least `min_cells` walkable cells
/// so isolated obstacle pockets (such as `.wor` midpoint pockets) are rejected.
pub(super) fn is_open_walkable_pos(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    world_id: i32,
    x: i32,
    y: i32,
    min_cells: usize,
) -> bool {
    if !is_walkable_pos(obstacles, world_id, x, y) {
        return false;
    }
    if min_cells <= 1 {
        return true;
    }
    let start = (x.div_euclid(32), y.div_euclid(32));
    let mut visited = HashSet::with_capacity(min_cells);
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);
    while let Some((gx, gy)) = queue.pop_front() {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = gx + dx;
            let ny = gy + dy;
            if visited.contains(&(nx, ny)) {
                continue;
            }
            if is_walkable_pos(obstacles, world_id, nx * 32 + 16, ny * 32 + 16) {
                visited.insert((nx, ny));
                if visited.len() >= min_cells {
                    return true;
                }
                queue.push_back((nx, ny));
            }
        }
    }
    false
}

pub(super) fn find_nearest_open_walkable(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    world_id: i32,
    x: i32,
    y: i32,
    min_cells: usize,
    max_radius: i32,
) -> Option<(i32, i32)> {
    if is_open_walkable_pos(obstacles, world_id, x, y, min_cells) {
        return Some((x, y));
    }
    let gx = x.div_euclid(32);
    let gy = y.div_euclid(32);
    for r in 1..=max_radius {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let cx = (gx + dx) * 32 + 16;
                let cy = (gy + dy) * 32 + 16;
                if is_open_walkable_pos(obstacles, world_id, cx, cy, min_cells) {
                    return Some((cx, cy));
                }
            }
        }
    }
    None
}

fn cell_obstacle_raw(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    world_id: i32,
    gx: i32,
    gy: i32,
) -> Option<u8> {
    let rx = gx.div_euclid(16);
    let ry = gy.div_euclid(32);
    if let Some(regs) = real_regions.get(&world_id) {
        if !regs.contains(&(rx, ry)) {
            return None;
        }
    }
    let cx = gx.rem_euclid(16) as usize;
    let cy = gy.rem_euclid(32) as usize;
    obstacles
        .get(&(world_id, rx, ry))
        .map(|g| jx_data::obstacle_raw(g, cx * 32 + cy))
}

fn obstacle_edge_open(raw: u8, dx: i32, dy: i32) -> bool {
    if jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL {
        return true;
    }
    match jx_data::raw_obstacle_type(raw) {
        jx_data::OBSTACLE_TYPE_LT => (dx == 1 && dy == 0) || (dx == 0 && dy == 1),
        jx_data::OBSTACLE_TYPE_RT => (dx == -1 && dy == 0) || (dx == 0 && dy == 1),
        jx_data::OBSTACLE_TYPE_LB => (dx == 1 && dy == 0) || (dx == 0 && dy == -1),
        jx_data::OBSTACLE_TYPE_RB => (dx == -1 && dy == 0) || (dx == 0 && dy == -1),
        _ => false,
    }
}

fn can_step_obstacle_cell(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    world_id: i32,
    gx: i32,
    gy: i32,
    dx: i32,
    dy: i32,
) -> bool {
    cell_obstacle_raw(obstacles, real_regions, world_id, gx, gy)
        .zip(cell_obstacle_raw(obstacles, real_regions, world_id, gx + dx, gy + dy))
        .is_some_and(|(a, b)| obstacle_edge_open(a, dx, dy) && obstacle_edge_open(b, -dx, -dy))
}

pub(super) fn is_fully_walkable_cell(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    world_id: i32,
    gx: i32,
    gy: i32,
) -> bool {
    cell_obstacle_raw(obstacles, real_regions, world_id, gx, gy)
        .is_some_and(|raw| jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL)
}

/// Builds a playable mask for `world_id` by flood-filling strictly `OBSTACLE_NULL` cells inside
/// `real_regions`, seeded exclusively from revive points and live NPCs (never traps) so hollow
/// building/cliff/water interiors and off-map voids are excluded.
pub(super) fn build_playable_mask(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    world_id: i32,
    is_indoor: bool,
    revive_cells: &[(i32, i32)],
    npc_cells: &[(i32, i32)],
) -> Option<crate::listen::PlayableMask> {
    let revive_set: HashSet<(i32, i32)> = revive_cells
        .iter()
        .copied()
        .filter(|&(gx, gy)| is_fully_walkable_cell(obstacles, real_regions, world_id, gx, gy))
        .collect();
    let mut npc_counts: HashMap<(i32, i32), usize> = HashMap::new();
    for &(gx, gy) in npc_cells {
        if is_fully_walkable_cell(obstacles, real_regions, world_id, gx, gy) {
            *npc_counts.entry((gx, gy)).or_insert(0) += 1;
        }
    }
    if revive_set.is_empty() && npc_counts.is_empty() {
        return None;
    }

    let mut visited = crate::listen::PlayableMask::default();
    let mut comps: Vec<(bool, usize, Vec<(i32, i32)>)> = Vec::new();
    let mut seeds: Vec<(i32, i32)> = revive_set
        .iter()
        .copied()
        .chain(npc_counts.keys().copied())
        .collect();
    seeds.sort_unstable();
    seeds.dedup();

    for seed in seeds {
        if !visited.insert(seed.0, seed.1) {
            continue;
        }
        let mut queue = VecDeque::from([seed]);
        let mut cells = Vec::new();
        let mut has_revive = false;
        let mut npc_count = 0usize;
        while let Some((gx, gy)) = queue.pop_front() {
            if is_fully_walkable_cell(obstacles, real_regions, world_id, gx, gy) {
                if revive_set.contains(&(gx, gy)) {
                    has_revive = true;
                }
                npc_count += npc_counts.get(&(gx, gy)).copied().unwrap_or(0);
                cells.push((gx, gy));
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = gx + dx;
                let ny = gy + dy;
                if can_step_obstacle_cell(obstacles, real_regions, world_id, gx, gy, dx, dy)
                    && visited.insert(nx, ny)
                {
                    queue.push_back((nx, ny));
                }
            }
        }
        comps.push((has_revive, npc_count, cells));
    }

    let mut mask = crate::listen::PlayableMask::default();
    for &(has_revive, npc_count, ref cells) in &comps {
        if has_revive || (is_indoor && npc_count >= 1) || npc_count >= 3 {
            for &(gx, gy) in cells {
                mask.insert(gx, gy);
            }
        }
    }
    if mask.is_empty() {
        if let Some((_, _, cells)) = comps
            .iter()
            .max_by_key(|&(_, npc_count, ref cells)| (npc_count, cells.len()))
        {
            for &(gx, gy) in cells {
                mask.insert(gx, gy);
            }
        }
    }
    (!mask.is_empty()).then_some(mask)
}

pub(super) fn has_clear_walkable_margin(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    world_id: i32,
    gx: i32,
    gy: i32,
    margin: i32,
) -> bool {
    for dy in -margin..=margin {
        for dx in -margin..=margin {
            if !is_fully_walkable_cell(obstacles, real_regions, world_id, gx + dx, gy + dy) {
                return false;
            }
        }
    }
    true
}

fn has_clear_playable_margin(
    playable: &crate::listen::PlayableMask,
    gx: i32,
    gy: i32,
    margin: i32,
) -> bool {
    for dy in -margin..=margin {
        for dx in -margin..=margin {
            if !playable.contains(gx + dx, gy + dy) {
                return false;
            }
        }
    }
    true
}

fn has_trap_within(
    traps: &impl Lookup<CellKey, u32>,
    world_id: i32,
    gx: i32,
    gy: i32,
    margin: i32,
) -> bool {
    if margin < 0 {
        return false;
    }
    for dy in -margin..=margin {
        for dx in -margin..=margin {
            if traps.get(&(world_id, gx + dx, gy + dy)).is_some() {
                return true;
            }
        }
    }
    false
}

/// Finds a safe teleport landing spot a small standoff distance away from `(x, y)`
/// inside the guaranteed-playable mask so players never land inside hollow terrain pockets,
/// off-map voids, flush against walls/cliffs, or on doorway traps.
#[allow(clippy::too_many_arguments)]
pub(super) fn find_safe_quest_tp_landing(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    real_regions: &HashMap<i32, HashSet<(i32, i32)>>,
    traps: &impl Lookup<CellKey, u32>,
    playable: Option<&crate::listen::PlayableMask>,
    world_id: i32,
    x: i32,
    y: i32,
    is_indoor: bool,
) -> Option<(i32, i32)> {
    let gx = x.div_euclid(32);
    let gy = y.div_euclid(32);
    let min_open = if is_indoor { 16 } else { MIN_OUTDOOR_OPEN_CELLS };

    let cell_walkable = |cgx: i32, cgy: i32| -> bool {
        if let Some(mask) = playable {
            mask.contains(cgx, cgy)
        } else {
            is_fully_walkable_cell(obstacles, real_regions, world_id, cgx, cgy)
        }
    };

    let cell_safe = |cgx: i32, cgy: i32, clear_margin: i32, trap_margin: i32, need_open: usize| -> bool {
        if has_trap_within(traps, world_id, cgx, cgy, trap_margin) {
            return false;
        }
        let cx = cgx * 32 + 16;
        let cy = cgy * 32 + 16;
        if let Some(mask) = playable {
            has_clear_playable_margin(mask, cgx, cgy, clear_margin)
        } else {
            has_clear_walkable_margin(obstacles, real_regions, world_id, cgx, cgy, clear_margin)
                && is_open_walkable_pos(obstacles, world_id, cx, cy, need_open)
        }
    };

    // Bounded 4-neighbor BFS from the target (or nearest walkable cell within radius 6)
    // so landing spots stay on the same side of walls instead of jumping over large obstacles.
    let mut seed = None;
    'find_seed: for r in 0i32..=6 {
        let mut best: Option<(i32, i32, i32)> = None;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let cgx = gx + dx;
                let cgy = gy + dy;
                if !cell_walkable(cgx, cgy) {
                    continue;
                }
                let dist_sq = dx * dx + dy * dy;
                if best.is_none_or(|b| dist_sq < b.0) {
                    best = Some((dist_sq, cgx, cgy));
                }
            }
        }
        if let Some((_, sx, sy)) = best {
            seed = Some((sx, sy));
            break 'find_seed;
        }
    }

    if let Some((sx, sy)) = seed {
        const MAX_BFS_STEPS: i32 = 12;
        let mut visited: HashSet<(i32, i32)> = HashSet::new();
        let mut reachable: Vec<(i32, i32, i32)> = Vec::new();
        let mut queue: VecDeque<(i32, i32, i32)> = VecDeque::new();
        visited.insert((sx, sy));
        queue.push_back((sx, sy, 0));
        while let Some((cgx, cgy, steps)) = queue.pop_front() {
            if cell_walkable(cgx, cgy) {
                reachable.push((cgx, cgy, steps));
            }
            if steps >= MAX_BFS_STEPS {
                continue;
            }
            let has_obs = cell_obstacle_raw(obstacles, real_regions, world_id, cgx, cgy).is_some();
            for (ddx, ddy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nx = cgx + ddx;
                let ny = cgy + ddy;
                if visited.contains(&(nx, ny)) {
                    continue;
                }
                let can_step = if has_obs {
                    if !can_step_obstacle_cell(obstacles, real_regions, world_id, cgx, cgy, ddx, ddy)
                    {
                        false
                    } else if let Some(mask) = playable {
                        !is_fully_walkable_cell(obstacles, real_regions, world_id, nx, ny)
                            || mask.contains(nx, ny)
                    } else {
                        true
                    }
                } else {
                    cell_walkable(nx, ny)
                };
                if !can_step {
                    continue;
                }
                visited.insert((nx, ny));
                queue.push_back((nx, ny, steps + 1));
            }
        }

        let pick_reachable = |r_min: i32, clear_margin: i32, trap_margin: i32, need_open: usize| {
            reachable
                .iter()
                .copied()
                .filter(|&(cgx, cgy, _)| {
                    let cheb = (cgx - gx).abs().max((cgy - gy).abs());
                    cheb >= r_min && cell_safe(cgx, cgy, clear_margin, trap_margin, need_open)
                })
                .min_by_key(|&(cgx, cgy, steps)| {
                    let dx = cgx - gx;
                    let dy = cgy - gy;
                    (dx * dx + dy * dy, steps)
                })
                .map(|(cgx, cgy, _)| (cgx * 32 + 16, cgy * 32 + 16))
        };

        let r_min = if is_indoor { 2 } else { 3 };
        if let Some(pos) = pick_reachable(r_min, 2, 1, min_open)
            .or_else(|| pick_reachable(2, 1, 0, min_open))
            .or_else(|| pick_reachable(1, 0, 0, min_open))
            .or_else(|| pick_reachable(0, 0, 0, 8))
            .or_else(|| pick_reachable(0, 0, -1, 0))
        {
            return Some(pos);
        }
    }

    let search_ring = |r_min: i32, r_max: i32, clear_margin: i32, trap_margin: i32, need_open: usize| {
        for r in r_min..=r_max {
            let mut best: Option<(i32, i32, i32)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let cgx = gx + dx;
                    let cgy = gy + dy;
                    if !cell_safe(cgx, cgy, clear_margin, trap_margin, need_open) {
                        continue;
                    }
                    let cx = cgx * 32 + 16;
                    let cy = cgy * 32 + 16;
                    let dist_sq = dx * dx + dy * dy;
                    if best.is_none_or(|b| dist_sq < b.0) {
                        best = Some((dist_sq, cx, cy));
                    }
                }
            }
            if let Some((_, cx, cy)) = best {
                return Some((cx, cy));
            }
        }
        None
    };

    search_ring(if is_indoor { 2 } else { 3 }, 28, 2, 1, min_open)
        .or_else(|| search_ring(2, 36, 1, 0, min_open))
        .or_else(|| search_ring(1, 64, 0, 0, min_open))
        .or_else(|| {
            if is_indoor {
                search_ring(0, 32, 0, -1, 8)
            } else {
                None
            }
        })
        .or_else(|| playable.and_then(|mask| mask.nearest_cell(gx, gy, traps, world_id)))
}

pub(super) fn resolve_starter_spawn(
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    loaded_worlds: &HashMap<i32, (i32, i32)>,
    revive_positions: &HashMap<(i32, i32), (i32, i32)>,
    default_revive: &HashMap<i32, (i32, i32)>,
    fallback: (i32, i32, i32),
    target_world: i32,
) -> (i32, i32, i32) {
    if target_world > 0 && loaded_worlds.contains_key(&target_world) {
        if let Some(&(rx, ry)) = default_revive.get(&target_world) {
            if is_open_walkable_pos(obstacles, target_world, rx, ry, MIN_OUTDOOR_OPEN_CELLS) {
                return (target_world, rx, ry);
            }
        }
        let mut candidates: Vec<(i32, i32, i32)> = revive_positions
            .iter()
            .filter_map(|(&(w, id), &(rx, ry))| (w == target_world).then_some((id, rx, ry)))
            .collect();
        candidates.sort_by_key(|c| c.0);
        for (_, rx, ry) in candidates {
            if is_open_walkable_pos(obstacles, target_world, rx, ry, MIN_OUTDOOR_OPEN_CELLS) {
                return (target_world, rx, ry);
            }
        }
        if let Some(&(wx, wy)) = loaded_worlds.get(&target_world) {
            if let Some((nx, ny)) = find_nearest_open_walkable(
                obstacles,
                target_world,
                wx,
                wy,
                MIN_OUTDOOR_OPEN_CELLS,
                40,
            ) {
                return (target_world, nx, ny);
            }
        }
    }
    fallback
}

fn is_emei_later_skill(faction: &str, id: u16) -> bool {
    crate::player::faction_id_u8(faction) == Some(4) && matches!(id, 712 | 1061 | 1062 | 1114)
}

pub(super) fn has_vip_skillbook(stats: &CharacterStats, faction: &str) -> bool {
    crate::player::sect_skill_list(faction).iter().all(|&id| stats.have_magic(id) >= 1)
        && !stats.skills.iter().any(|skill| {
            skill.id >= 1000 && !is_emei_later_skill(faction, skill.id)
        })
}

pub(super) fn rebuild_vip_skillbook(stats: &mut CharacterStats, faction: &str) {
    // Keep saved Emei legacy levels and practice EXP when a test account needs repair.
    let preserved: Vec<_> = stats.skills.iter()
        .filter(|skill| CharacterStats::is_basic_attack(skill.id) || is_emei_later_skill(faction, skill.id))
        .cloned()
        .collect();
    stats.skills.clear();
    for &id in crate::player::sect_skill_list(faction) {
        stats.learn_magic(id, if id == 210 { 10 } else { 20 });
    }
    stats.skills.extend(preserved);
}

pub(super) fn enter_role(world: &World, acct_name: &str, role_name: &str, session_id: u64) -> String {
    let mut cached_reply: Option<(String, bool)> = None;
    // Switching to another role of this account leaves the party (spec R5).
    let switching = world
        .accounts
        .lock()
        .expect("accounts")
        .get(acct_name)
        .and_then(|a| a.role.as_ref())
        .is_some_and(|r| r.name != role_name);
    if switching {
        crate::team::leave_party(world, acct_name);
    }
    // If switching away from a different loaded role on this account, flush + unlock the old role first.
    let old_role_data = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let record = accounts
            .entry(acct_name.to_string())
            .or_insert_with(|| Account {
                password: String::new(),
                role: None,
                active_session: Some(session_id),
            });
        if let Some(existing) = record.role.as_mut() {
            if existing.name == role_name {
                record.active_session = Some(session_id);
                // Match `KPlayerTask::ClearTempVar`: a new login session starts with clean temp vars.
                existing.stats.task_temps.clear();
                // New login session resets death revival point back to login `rev_pos`.
                existing.stats.death_rev_pos = None;
                let mut relocated = false;
                if existing.stats.logout_rv {
                    // `KPlayer::SavePlayerBaseInfo` (`0x080d7b60`) / `KPlayer::Load` (`0x080d8a90`):
                    // `SetLogoutRV(1)` forces login back at `m_sLoginRevivalPos` with `fight_state = 0`.
                    let safe = world.resolve_revive_pos(
                        existing.stats.rev_pos.0,
                        existing.stats.rev_pos.1,
                        existing.world,
                    );
                    existing.world = safe.0;
                    existing.x = safe.1;
                    existing.y = safe.2;
                    existing.last_trap_id = 0;
                    existing.stats.fight_state = 0;
                    existing.stats.logout_rv = false;
                    relocated = true;
                }
                let min_cells = if world.indoor_worlds.contains(&existing.world) {
                    1
                } else {
                    MIN_OUTDOOR_OPEN_CELLS
                };
                if !is_open_walkable_pos(&world.obstacles, existing.world, existing.x, existing.y, min_cells) {
                    let safe = world.resolve_revive_pos(
                        existing.stats.rev_pos.0,
                        existing.stats.rev_pos.1,
                        existing.world,
                    );
                    existing.world = safe.0;
                    existing.x = safe.1;
                    existing.y = safe.2;
                    existing.last_trap_id = 0;
                    let _ = sync_zone_fight_state(&world.safe_zones, existing);
                    existing.pending_msgs.push(
                        "Hệ thống phát hiện vị trí bị kẹt và đã đưa bạn về điểm hồi sinh an toàn."
                            .into(),
                    );
                    relocated = true;
                }
                let issued = world.modules.on_enter(world, existing, acct_name);
                cached_reply = Some((
                    format!("ok {} {} {} {}\n", existing.name, existing.world, existing.x, existing.y),
                    relocated || issued,
                ));
                None
            } else {
                record.role.take().map(|r| r.to_role_data(acct_name))
            }
        } else {
            None
        }
    };
    if let Some((reply, needs_save)) = cached_reply {
        if needs_save {
            save_account_snapshot(world, acct_name);
        }
        // The role stays in its party; the new client has no party data yet.
        crate::team::on_enter_same_role(world, acct_name);
        let mut accounts = world.accounts.lock().expect("accounts");
        let line = crate::pk::revenge_line(&accounts, acct_name);
        if let Some(role) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) {
            role.pending_events.push(line);
        }
        drop(accounts);
        run_enter_script(world, acct_name);
        return reply;
    }
    if let Some(old_data) = old_role_data {
        if world.save_tx.is_some() {
            let _ = save_role_sync(world, old_data, true);
        }
    }

    let apply_vip_if_needed = |s: &mut CharacterStats| {
        let lower = acct_name.to_ascii_lowercase();
        let is_female = matches!(
            lower.as_str(),
            "nu" | "ngami" | "thuyyen" | "gm_nu" | "vip_nu" | "girl" | "female"
        ) || lower.ends_with("_nu") || lower.ends_with("_f");
        if is_female {
            s.sex = 1;
        }
        let is_vip = matches!(
            lower.as_str(),
            "gm" | "vip" | "duongmon" | "thieulam" | "thienvuong" | "ngudoc" | "nu" | "ngami"
                | "thuyyen" | "caibang" | "thiennhan" | "vodang" | "conlon" | "gm_nu" | "vip_nu"
        );
        let vip_faction = match lower.as_str() {
            "thieulam" => "少林派",
            "thienvuong" => "天王帮",
            "ngudoc" => "五毒教",
            "nu" | "ngami" | "gm_nu" | "vip_nu" => "峨嵋派",
            "thuyyen" => "翠烟门",
            "caibang" => "丐帮",
            "thiennhan" => "天忍教",
            "vodang" => "武当派",
            "conlon" => "昆仑派",
            _ => if is_female { "峨嵋派" } else { "唐门" },
        };
        let vip_series: u8 = match vip_faction {
            "少林派" | "天王帮" => 0,
            "唐门" | "五毒教" => 1,
            "峨嵋派" | "翠烟门" => 2,
            "丐帮" | "天忍教" => 3,
            "武当派" | "昆仑派" => 4,
            _ => s.series,
        };
        let required_weapon_codes: &[i32] = match vip_faction {
            "唐门" => &[100, 101, 102],
            "少林派" => &[1, 2],
            "天王帮" => &[1, 3, 4],
            "五毒教" => &[1],
            "翠烟门" => &[1, 5],
            "丐帮" => &[2],
            "天忍教" => &[3],
            "昆仑派" => &[0, 1],
            _ => &[0],
        };
        let has_canonical_skills = has_vip_skillbook(s, vip_faction);
        let has_gold = s
            .equipped
            .iter()
            .flatten()
            .any(|i| i.quality == 2 && i.detail != 10);
        let needs_sect_weapons = !required_weapon_codes.iter().all(|&wc| {
            s.equipped[2].as_ref().is_some_and(|w| (w.detail as i32) * 100 + w.particular as i32 == wc)
                || s.bag.iter().any(|it| it.quality == 2 && (it.detail as i32) * 100 + it.particular as i32 == wc)
        });
        let needs_vip_stats = s.strength < 150 || s.dexterity < 150 || s.vitality < 150 || s.energy < 100 || s.equipped[10].is_none();
        if is_vip && (s.level < 150 || s.series != vip_series || !has_gold || !has_canonical_skills || needs_sect_weapons || needs_vip_stats) {
            s.series = vip_series;
            while s.level < 150 {
                let need = s.next_exp.max(1);
                s.add_exp(need, &world.player_tables);
            }
            let needed_pts = (150 - s.strength).max(0)
                + (150 - s.dexterity).max(0)
                + (150 - s.vitality).max(0)
                + (100 - s.energy).max(0);
            if s.attr_points < needed_pts + 295 {
                s.attr_points = needed_pts + 295;
            }
            if s.skill_points < 149 {
                s.skill_points = 149;
            }
            if s.strength < 150 {
                let _ = s.add_stat(StatKind::Strength, 150 - s.strength, &world.player_tables);
            }
            if s.dexterity < 150 {
                let _ = s.add_stat(StatKind::Dexterity, 150 - s.dexterity, &world.player_tables);
            }
            if s.vitality < 150 {
                let _ = s.add_stat(StatKind::Vitality, 150 - s.vitality, &world.player_tables);
            }
            if s.energy < 100 {
                let _ = s.add_stat(StatKind::Energy, 100 - s.energy, &world.player_tables);
            }
            s.cash = s.cash.max(100_000_000);
            for detail in 0..=2u8 {
                let have = s.potion_count(detail, 5);
                if have < 50 {
                    let _ = s.add_potion(&world.item_catalog, detail, 5, (50 - have) as u16, &mut || {
                        world.next_uid.fetch_add(1, Ordering::Relaxed)
                    });
                }
                s.quick_potions[detail as usize] = Some(QuickPotionRef {
                    genre: ITEM_GENRE_MEDICINE,
                    detail: detail as u16,
                    particular: 0,
                    level: 5,
                });
            }
            s.faction = vip_faction.to_string();
            let camp = crate::player::faction_camp(&s.faction);
            if s.camp == 0 {
                s.camp = camp;
            }
            s.cur_camp = camp;
            rebuild_vip_skillbook(s, vip_faction);
            s.recalc_equip_bonuses(&world.player_tables);
            if s.equipped[10].is_none() {
                let horse_uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                if let Some(horse_item) = world
                    .item_catalog
                    .templates
                    .iter()
                    .find(|t| t.detail == 10 && t.particular == 5 && t.req_level >= 80)
                    .or_else(|| world.item_catalog.templates.iter().find(|t| t.detail == 10 && t.req_level >= 80))
                    .and_then(|t| {
                        world.item_catalog.make_lua_item(
                            crate::item::ITEM_GENRE_EQUIP,
                            10,
                            u16::from(t.particular),
                            t.level,
                            0,
                            horse_uid,
                        )
                    })
                {
                    if s.add_to_bag(horse_item).is_ok() {
                        let _ = s.equip_from_bag(horse_uid, &world.player_tables);
                    }
                }
            }
            if !has_gold {
                // Grant Định Quốc (set 33) + An Bang (set 34) from `004/goldequip.txt` via catalog.
                let gold_ids: Vec<i32> = world
                    .item_catalog
                    .gold_equips
                    .iter()
                    .filter(|tpl| tpl.set_id == 33 || tpl.set_id == 34)
                    .map(|tpl| i32::from(tpl.gold_id))
                    .collect();
                for gid in gold_ids {
                    let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                    if let Some(it) = world.item_catalog.make_gold_equip_by_id(gid, uid, u64::from(uid)) {
                        if s.add_to_bag(it).is_ok() {
                            let _ = s.equip_from_bag(uid, &world.player_tables);
                        }
                    }
                }
            }
            // Ensure sect-specific Hoàng Kim weapons from `004/goldequip.txt` (fallback to level-10 weapon template).
            let vip_fid = u8::try_from(crate::player::faction_id(vip_faction)).ok();
            for (idx, &wc) in required_weapon_codes.iter().enumerate() {
                let already = s.equipped[2]
                    .as_ref()
                    .is_some_and(|w| (w.detail as i32) * 100 + w.particular as i32 == wc)
                    || s.bag
                        .iter()
                        .any(|it| it.quality == 2 && (it.detail as i32) * 100 + it.particular as i32 == wc);
                if already {
                    continue;
                }
                let detail = (wc / 100) as u16;
                let particular = (wc % 100) as u16;
                let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                let wp = world
                    .item_catalog
                    .gold_equips
                    .iter()
                    .find(|tpl| tpl.detail == detail && tpl.particular == particular && tpl.req_faction == vip_fid)
                    .or_else(|| {
                        world
                            .item_catalog
                            .gold_equips
                            .iter()
                            .find(|tpl| tpl.detail == detail && tpl.particular == particular)
                    })
                    .and_then(|tpl| {
                        world
                            .item_catalog
                            .make_gold_equip_by_id(i32::from(tpl.gold_id), uid, u64::from(uid))
                    })
                    .or_else(|| {
                        world
                            .item_catalog
                            .make_lua_item(crate::item::ITEM_GENRE_EQUIP, detail, particular, 10, vip_series, uid)
                    });
                if let Some(wp) = wp {
                    if s.add_to_bag(wp).is_ok() && idx == 0 {
                        let _ = s.equip_from_bag(uid, &world.player_tables);
                    }
                }
            }
            s.life = s.life_max;
            s.mana = s.mana_max;
            s.stamina = s.stamina_max;
            true
        } else {
            false
        }
    };

    let make_starter = || {
        let mut s = CharacterStats::new_wood(&world.player_tables);
        if !apply_vip_if_needed(&mut s) {
            s.cash = 500;
        }
        let mut r = Role {
            name: role_name.to_string(),
            world: world.spawn_world,
            x: world.spawn_x,
            y: world.spawn_y,
            stats: s,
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
            last_view_equip_frame: None,
            menu_state: 0,
            trade_banner: String::new(),
            muted_channels: 0,
            pk_switch_at: None,
            revenge: None,
            dir: 0,
            last_pushed_sflags: 0,
            last_quest_hash: 0,
            team_id: 0,
            is_simbot: false,
            dev_flags: DevFlags::default(),
        };
        let _ = sync_zone_fight_state(&world.safe_zones, &mut r);
        r.stat_dirty = false;
        r
    };

    let (mut loaded_role, rescued) = if let Some(goddess) = &world.goddess {
        match goddess.load_role(role_name) {
            Ok(data) => {
                if !data.account.eq_ignore_ascii_case(acct_name) {
                    let _ = goddess.unlock_role(role_name);
                    return "fail role_taken\n".to_string();
                }
                world
                    .next_uid
                    .fetch_max(data.max_item_uid().saturating_add(1), Ordering::Relaxed);
                let default_spawn = if data.x == 0 && data.y == 0 {
                    resolve_starter_spawn(
                        &world.obstacles,
                        &world.loaded_worlds,
                        &world.revive_positions,
                        &world.default_revive,
                        (world.spawn_world, world.spawn_x, world.spawn_y),
                        data.world,
                    )
                } else {
                    world.resolve_revive_pos(data.rev_pos.0, data.rev_pos.1, data.world)
                };
                let is_brand_new = data.x == 0 && data.y == 0 && data.bag.is_empty();
                let mut r = Role::from_role_data(
                    &data,
                    &world.player_tables,
                    &world.item_catalog,
                    &world.obstacles,
                    default_spawn,
                );
                {
                    let tongs = world.tongs.lock().expect("tongs");
                    crate::tong::sync_role_with_manager(&tongs, &mut r);
                }
                world.map_rules.apply(r.world, &mut r.stats);
                {
                    let mut pending = world.pending_dismiss_mates.lock().expect("pending_dismiss_mates");
                    if pending.get(&r.name).is_some_and(|d| d == &r.stats.mate_name) {
                        r.stats.mate_name.clear();
                        pending.remove(&r.name);
                        r.stat_dirty = true;
                    }
                }
                restore_timed_buff_bonuses(world, &mut r.stats);
                if r.stats.refresh_passives(&world.player_tables, || world.root.lock().expect("root")) {
                    // The saved values were cut to the maximum without the passive skills.
                    let stats = &mut r.stats;
                    stats.life = stats.life.max(data.life.min(stats.life_max));
                    stats.mana = stats.mana.max(data.mana.min(stats.mana_max));
                }
                let vip_upgraded = apply_vip_if_needed(&mut r.stats);
                let min_cells = if world.indoor_worlds.contains(&r.world) {
                    1
                } else {
                    MIN_OUTDOOR_OPEN_CELLS
                };
                let rescued = if !is_open_walkable_pos(&world.obstacles, r.world, r.x, r.y, min_cells) {
                    r.world = default_spawn.0;
                    r.x = default_spawn.1;
                    r.y = default_spawn.2;
                    r.last_trap_id = 0;
                    r.pending_msgs.push(
                        "Hệ thống phát hiện vị trí bị kẹt và đã đưa bạn về điểm hồi sinh an toàn."
                            .into(),
                    );
                    true
                } else {
                    is_brand_new || vip_upgraded || data.logout_rv || r.world != data.world || r.x != data.x || r.y != data.y
                };
                let _ = sync_zone_fight_state(&world.safe_zones, &mut r);
                r.stat_dirty = false;
                (r, rescued)
            }
            Err(ClientError::Remote { code, .. }) if code == "not_found" => {
                let starter = make_starter();
                let init_data = starter.to_role_data(acct_name);
                if let Err(err) = goddess.create_role(init_data) {
                    match err.remote_code() {
                        Some(rc) => return format!("fail {rc}\n"),
                        None => {
                            eprintln!("goddess create fallback to RAM ({err})");
                        }
                    }
                } else if let Err(err) = goddess.load_role(role_name) {
                    if let Some(rc) = err.remote_code() {
                        return format!("fail {rc}\n");
                    }
                }
                (starter, false)
            }
            Err(ClientError::Remote { code, .. }) => {
                return format!("fail {code}\n");
            }
            Err(ClientError::Transport(err)) => {
                eprintln!("goddess enter fallback to RAM ({err})");
                (make_starter(), false)
            }
        }
    } else {
        (make_starter(), false)
    };

    let issued = world.modules.on_enter(world, &mut loaded_role, acct_name);
    let (reply, role_out, online, drained_persisted_whispers) = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let record = accounts
            .entry(acct_name.to_string())
            .or_insert_with(|| Account {
                password: String::new(),
                role: None,
                active_session: Some(session_id),
            });
        if record.active_session.is_some_and(|s| s != session_id) {
            return "fail account_online\n".to_string();
        }
        record.active_session = Some(session_id);
        let role_out = loaded_role.name.clone();
        let is_bot = loaded_role.is_simbot;
        let invisible = loaded_role.stats.social.invisible;
        let mut offline_whispers: Vec<jx_role::OfflineWhisper> = Vec::new();
        let mut drained_persisted_whispers = false;
        if !is_bot {
            let mut social_rt = world.social.lock().expect("social");
            let deleted_offline = social_rt.apply_pending_deletes(&role_out, &mut loaded_role.stats.social);
            if deleted_offline {
                loaded_role.stat_dirty = true;
            }
            if !loaded_role.stats.social.offline_whispers.is_empty() {
                offline_whispers.extend(std::mem::take(&mut loaded_role.stats.social.offline_whispers));
                drained_persisted_whispers = true;
                loaded_role.stat_dirty = true;
            }
            offline_whispers.extend(social_rt.take_offline_whispers(&role_out));
            social_rt.record_known_role(&role_out, &loaded_role.stats.social.blacklist);
        }
        let reply = format!(
            "ok {} {} {} {}\n",
            loaded_role.name, loaded_role.world, loaded_role.x, loaded_role.y
        );
        record.role = Some(loaded_role);
        if !is_bot {
            let sync_lines = accounts
                .get(acct_name)
                .and_then(|a| a.role.as_ref())
                .map(|r| crate::social::format_sync_lines(r, &accounts))
                .unwrap_or_default();
            if let Some(r) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) {
                r.dev_flags = DevFlags::default();
                let no_spawn = u8::from(
                    world
                        .no_spawn_worlds
                        .lock()
                        .expect("no_spawn_worlds")
                        .contains(&r.world),
                );
                r.pending_events.push(format!("tt_flags 0 0 0 0 {no_spawn}"));
                r.pending_events.extend(sync_lines);
                let mut datau_out = String::new();
                emit_datau_lines(
                    r,
                    false,
                    &world.modules,
                    Some(&world.root),
                    &world.player_tables,
                    &world.item_catalog,
                    &mut datau_out,
                );
                r.pending_events.extend(datau_out.lines().map(str::to_string));
                // Deliver queued offline whispers AFTER `friend_sync_*` so the client already knows
                // whether each sender is a friend (pink `TextColorFriend` vs `TextColorUnknown`).
                let whisper_muted = (r.muted_channels & (1u32 << 4)) != 0;
                if !whisper_muted {
                    for w in offline_whispers {
                        if !crate::social::blocks_communication(&r.stats.social, &w.from) {
                            let from_tok = crate::social::wire_token(&w.from);
                            r.pending_events.push(format!("chat whisper {from_tok} {}", w.text));
                        }
                    }
                }
            }
            if !invisible {
                crate::social::notify_presence_change(&mut accounts, acct_name, &role_out, true);
            }
        }
        let online = accounts.values().filter(|a| a.role.is_some()).count() as u32;
        (reply, role_out, online, drained_persisted_whispers)
    };
    if rescued || issued || drained_persisted_whispers {
        save_account_snapshot(world, acct_name);
    }
    world.online_count.store(online, Ordering::Relaxed);
    if let Some(btx) = &world.bishop_tx {
        let _ = btx.send(GsToBishop::PlayerState {
            account: acct_name.to_string(),
            role: role_out,
            online: true,
        });
    }
    run_enter_script(world, acct_name);
    reply
}

/// The script of a pack for a character that comes into the game. The original server runs
/// `\script\global\login.lua` here (`KPlayer::LaunchPlayer`), which is full of later events.
const ENTER_SCRIPT: &str = r"\script\enter_game.lua";

/// Runs `main` of [`ENTER_SCRIPT`], if the data has it. The caller holds no lock. The player gets
/// the result after the answer to the login.
fn run_enter_script(world: &World, acct_name: &str) {
    if !world.root.lock().expect("root").exists(ENTER_SCRIPT) {
        return;
    }
    let is_player = world
        .accounts
        .lock()
        .expect("accounts")
        .get(acct_name)
        .and_then(|a| a.role.as_ref())
        .is_some_and(|role| !role.is_simbot);
    if !is_player {
        return;
    }
    let (outcome, snap) = match run_role_script(world, acct_name, ENTER_SCRIPT, "main") {
        Ok(ran) => ran,
        Err(err) => {
            eprintln!("{ENTER_SCRIPT}: {err}");
            return;
        }
    };
    let other_deliveries = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) else {
            return;
        };
        let (prev_world, prev_fight) = (role.world, role.stats.fight_state);
        (role.world, role.x, role.y) = (snap.world, snap.x, snap.y);
        role.stats = snap.stats;
        let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
        let changed_map = prev_world != role.world;
        let mut out = String::new();
        emit_script_outcome(
            ENTER_SCRIPT.to_string(),
            outcome,
            role,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        role.pending_events.extend(out.lines().map(str::to_string));
        if changed_map {
            world.modules.on_map_change(world, &mut accounts, acct_name);
        }
        apply_other_script_players_locked(world, &mut accounts, ENTER_SCRIPT, snap.others)
    };
    deliver_other_script_players(world, other_deliveries);
    save_account_snapshot(world, acct_name);
}

/// 1-based quick slot number from a command argument.
pub(super) fn parse_quick_slot(arg: &str) -> Option<usize> {
    arg.parse().ok().filter(|n| (1..=jx_role::QUICK_SLOTS).contains(n))
}

pub(super) fn format_potion_use_msg(tpl: &PotionTemplate) -> String {
    let mut parts = Vec::new();
    for eff in &tpl.effects {
        let secs = eff.frames as f32 / 18.0;
        match eff.attr_id {
            153 => parts.push(format!("+{} Sinh lực/0.56s trong {secs:.1}s", eff.rate)),
            154 => parts.push(format!("+{} Nội lực/0.56s trong {secs:.1}s", eff.rate)),
            95 => parts.push(format!("+{} Thể lực/0.56s trong {secs:.1}s", eff.rate)),
            109 => parts.push("Giải độc".to_string()),
            _ => {}
        }
    }
    if parts.is_empty() {
        format!("Đã dùng [{}].", tpl.name)
    } else {
        format!("Đã dùng [{}] ({}).", tpl.name, parts.join(", "))
    }
}

/// Applies a curse to every valid monster and hostile player within `curse_cells` around `(tx, ty)`.
/// Returns `(world, "pcurse ...")` lines to broadcast after releasing locks.
#[allow(clippy::too_many_arguments)]
fn apply_curse_aoe(
    world: &World,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [crate::combat::NpcInstance],
    attacker_name: &str,
    target_world: i32,
    tx: i32,
    ty: i32,
    skill_id: u16,
    skill_lv: i32,
    curse: &crate::player::EvaluatedCurse,
    curse_cells: i32,
    primary_npc_idx: Option<usize>,
    skip_player_key: Option<&str>,
    now: u64,
) -> Vec<(i32, String)> {
    if let Some(pidx) = primary_npc_idx {
        let primary = &mut npcs[pidx];
        primary.apply_curse(now, curse);
        if primary.aggro.is_none() {
            primary.next_attack_tick = now + 8;
            primary.aggro = Some(attacker_name.to_string());
        }
    }
    if curse_cells > 0 {
        for (idx, other) in npcs.iter_mut().enumerate() {
            if Some(idx) == primary_npc_idx
                || other.world != target_world
                || other.kind != 0
                || other.state.is_dead()
            {
                continue;
            }
            if !crate::combat::in_missile_damage_cells((tx, ty), (other.x, other.y), curse_cells, false) {
                continue;
            }
            other.apply_curse(now, curse);
            if other.aggro.is_none() {
                other.next_attack_tick = now + 10;
                other.aggro = Some(attacker_name.to_string());
            }
        }
    }

    let mut pushes = Vec::new();
    if curse_cells > 0 {
        let hit_players: Vec<String> = if let Some(attacker) = accounts.get(attacker_name).and_then(|a| a.role.as_ref()) {
            accounts
                .iter()
                .filter_map(|(k, a)| Some((k, a.role.as_ref()?)))
                .filter(|(k, other)| {
                    k.as_str() != attacker_name
                        && Some(k.as_str()) != skip_player_key
                        && other.world == target_world
                        && !other.stats.is_dead()
                        && other.stats.fight_state != 0
                        && crate::pk::relation(attacker, other, k) == crate::pk::Relation::Enemy
                        && crate::combat::in_missile_damage_cells((tx, ty), (other.x, other.y), curse_cells, false)
                })
                .map(|(k, _)| k.clone())
                .collect()
        } else {
            Vec::new()
        };
        let state_frames = curse.duration_frames.max(18) as i32;
        for pkey in hit_players {
            if let Some(target) = accounts.get_mut(&pkey).and_then(|a| a.role.as_mut()) {
                target.status.apply_curse(now, curse);
                target.stats.apply_skill_state(skill_id, skill_lv, state_frames);
                target.stat_dirty = true;
                let ids = active_visual_state_ids(target, &world.player_tables, now);
                let phash = crate::team::fnv1a(&pkey);
                pushes.push((target_world, format!("pcurse {phash} {}\n", format_curses_field(&ids))));
            }
        }
    }
    pushes
}

pub(super) fn attack_player_target(world: &World, attacker_name: &str, target_hash: u32, skill_id: u16, now: u64) -> String {
    let mut accounts = world.accounts.lock().expect("accounts");
    let Some(target_key) = accounts
        .iter()
        .find(|(k, a)| a.role.is_some() && crate::team::fnv1a(k) == target_hash)
        .map(|(k, _)| k.clone())
    else {
        return "fail no_npc\n".to_string();
    };
    if target_key == attacker_name {
        return "fail no_self\n".to_string();
    }
    let [racc, tacc] = accounts.get_disjoint_mut([attacker_name, target_key.as_str()]);
    let (Some(racc), Some(tacc)) = (racc, tacc) else {
        return "fail no_npc\n".to_string();
    };
    let Some(attacker) = racc.role.as_mut() else {
        return "fail enter first\n".to_string();
    };
    let Some(target) = tacc.role.as_mut() else {
        return "fail no_npc\n".to_string();
    };
    if attacker.stats.is_dead() {
        return "fail player_dead\n".to_string();
    }
    if attacker.status.is_locked(now) {
        return "fail stunned\n".to_string();
    }
    if attacker.stats.fight_state == 0 {
        return "fail safe_zone\n".to_string();
    }
    if target.stats.is_dead() {
        return "fail target_dead\n".to_string();
    }
    if target.stats.fight_state == 0 {
        return "fail target_safe\n".to_string();
    }
    if target.world != attacker.world {
        return "fail no_npc\n".to_string();
    }
    if let Err(msg) = crate::pk::can_attack(attacker, target, &target_key) {
        return format!("msg {msg}\nfail pk_blocked\n");
    }
    let skill_lv = if CharacterStats::is_basic_attack(skill_id) {
        1
    } else {
        let lv = attacker.stats.effective_skill_level(skill_id, &world.player_tables);
        if lv < 1 {
            return "fail skill_not_learned\n".to_string();
        }
        if !attacker.stats.check_skill_req_level(skill_id, &world.player_tables) {
            return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
        }
        lv
    };
    let sdef = world.player_tables.skill_def(skill_id);
    if !CharacterStats::is_basic_attack(skill_id) {
        if let Some(d) = sdef {
            if d.skill_style == 3 {
                return "msg Kỹ năng bị động chỉ hỗ trợ cộng điểm, không thể trực tiếp thi triển.\nfail passive_skill\n".to_string();
            }
            if d.is_aura {
                return "msg Kỹ năng vòng sáng chỉ hỗ trợ, không thể dùng để tấn công trực tiếp.\nfail aura_skill\n".to_string();
            }
            if let Err(err) = d.check_horse(attacker.stats.horse) {
                return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
            }
            if let Err(eqt_limit) = d.check_weapon(attacker.stats.equipped_weapon_code()) {
                return format!(
                    "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
                    crate::player::weapon_limit_name(eqt_limit)
                );
            }
            let tgt = crate::player::SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: crate::player::SkillRelation::Enemy,
            };
            if let Err(err) = d.check_target(tgt) {
                return format!("fail {}\n", err.code());
            }
        }
    }
    let (cost_type, skill_cost) = if CharacterStats::is_basic_attack(skill_id) {
        (0u8, 0i32)
    } else {
        let Some(d) = sdef else {
            return "fail unknown_skill\n".to_string();
        };
        let root = world.root.lock().expect("root");
        d.skill_cost_at_level(&root, skill_lv)
    };
    if !attacker.can_pay_skill_cost(cost_type, skill_cost) {
        return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
    }
    let max_range = {
        let root = world.root.lock().expect("root");
        world.player_tables.skill_range_at_level(&root, skill_id, skill_lv) as f64 + 64.0
    };
    if scene_dist(target.x, target.y, attacker.x, attacker.y) > max_range {
        return "fail too_far\n".to_string();
    }
    if let Err(code) = attacker.check_skill_cadence(skill_id, now) {
        return format!("fail {code}\n");
    }
    if !attacker.try_pay_skill_cost(cost_type, skill_cost) {
        return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
    }
    attacker.commit_skill_timers(&world.player_tables, skill_id, now);
    if attacker.stats.move_state == MoveState::Sit {
        attacker.stats.move_state = MoveState::Stand;
    }
    attacker.last_combat_tick = now;
    let seed = now ^ (target_hash as u64) << 13 ^ (attacker.x as u64);
    let raw = damage_roll(attacker.stats.damage_min(), attacker.stats.damage_max(), seed ^ 0xA55A).max(1);
    // Also avoid running snapshot_equip_elem_damage on pure curses (they must not attach gear poison/elements).
    let eval = {
        let root = world.root.lock().expect("root");
        let sdef = world.player_tables.skill_def(skill_id);
        if sdef.is_some_and(|d| d.is_curse()) {
            crate::player::EvaluatedSkillDamage::default()
        } else {
            attacker.stats.eval_skill_hit(
                &root,
                &world.player_tables,
                sdef,
                skill_id,
                raw,
                skill_lv,
                seed ^ 0x5A5A,
            )
        }
    };
    // Apply curse/debuff BEFORE the damage so res-reduction curses take effect immediately.
    let is_curse_skill = sdef.is_some_and(|d| d.is_curse());
    let curse_eval = sdef.filter(|d| d.is_curse()).map(|d| {
        let root = world.root.lock().expect("root");
        let curse = d.evaluate_curse(&root, skill_id, skill_lv);
        (curse, d.aoe_cells())
    });
    if let Some((ref curse, _)) = curse_eval {
        target.status.apply_curse(now, curse);
        target
            .stats
            .apply_skill_state(skill_id, skill_lv, curse.duration_frames.max(18) as i32);
        target.stat_dirty = true;
    }
    let is_pure_curse =
        is_curse_skill && eval.phys_dmg <= 0 && eval.elem_dmg <= 0 && eval.poison_dmg <= 0;
    let is_basic = CharacterStats::is_basic_attack(skill_id);

    // Unified PvP `SkillStyle == 1` melee path (`KNpc::CastMeleeSkill` `0x0809bfa0`):
    // mirrors PvE so multi-hit `DoManyAttack` (`323` 5 hits, `41` 4 hits, `35` 3 hits, `318` 2 hits,
    // `322`/`324`/`325`/`32` fast strikes), `DoBlurAttack`, and `DoRunAttack` (`40` Đoạn Hồn Thích)
    // all deduct mana once and schedule independent child-skill strikes through `tick_pending_melee`.
    if !is_basic && !is_pure_curse && !is_curse_skill {
        if let Some(d) = sdef.filter(|d| d.skill_style == 1) {
            if let Some(child) = d.melee_child_skill(&world.player_tables) {
                let (worn, notices) =
                    attacker.stats.abrade_equipped(AbradeKind::Attack, seed ^ 0x4142_5241);
                if worn {
                    attacker.inv_dirty = true;
                    attacker.pending_msgs.extend(notices);
                }
                let (a_x, a_y, t_x, t_y) = (attacker.x, attacker.y, target.x, target.y);
                let a_world = attacker.world;
                let a_dir = if t_x != a_x || t_y != a_y {
                    dir8_from_delta((t_x - a_x) as f32, (t_y - a_y) as f32 * 0.5)
                } else {
                    attacker.dir
                };
                attacker.dir = a_dir;
                let a_dur_ms = attacker
                    .attack_interval_ms(&world.player_tables, skill_id, now)
                    .clamp(180, 1200) as u32;
                let a_act = action_kind_for_skill(&world.player_tables, skill_id);
                let attacker_hash = crate::team::fnv1a(attacker_name);
                let srv = if child.uses_server_missiles() { " srv" } else { "" };
                let mut cast_line = format!(
                    "pcast {attacker_hash} {a_act} {a_dir} {skill_id} {a_dur_ms} {a_x} {a_y} {t_x} {t_y}{srv}\n"
                );
                let base_seed = now ^ ((target_hash as u64) << 12) ^ ((skill_id as u64) << 4) ^ (a_x as u64);
                let mut strikes = Vec::new();
                match d.missles_form {
                    12 => {
                        let count = d.child_skill_num.max(1) as usize;
                        let mut fire_tick = now;
                        for step in 0..count {
                            let wait = d.melee_step_frames(step, base_seed ^ step as u64) as u64;
                            fire_tick += wait;
                            strikes.push(PendingMeleeStrike {
                                acct: attacker_name.to_string(),
                                world_id: a_world,
                                child_skill_id: child.id,
                                skill_lv,
                                target_npc_id: 0,
                                target_player: Some(target_key.clone()),
                                aim_x: t_x,
                                aim_y: t_y,
                                fire_tick,
                                seed: base_seed ^ ((step as u64).wrapping_mul(0x9E37_79B9)),
                            });
                        }
                    }
                    8 => {
                        let interval_ms = attacker.attack_interval_ms(&world.player_tables, skill_id, now);
                        let total = ((interval_ms * 18) / 1000).max(1);
                        let delay = ((total * 60 + 99) / 100).max(1) as u64;
                        strikes.push(PendingMeleeStrike {
                            acct: attacker_name.to_string(),
                            world_id: a_world,
                            child_skill_id: child.id,
                            skill_lv,
                            target_npc_id: 0,
                            target_player: Some(target_key.clone()),
                            aim_x: t_x,
                            aim_y: t_y,
                            fire_tick: now + delay,
                            seed: base_seed,
                        });
                    }
                    11 => {
                        let (speed_bonus, run_range) = {
                            let root = world.root.lock().expect("root");
                            (
                                d.run_attack_speed_bonus(&root, skill_lv),
                                world.player_tables.skill_range_at_level(&root, skill_id, skill_lv) as f64,
                            )
                        };
                        let run_speed = (world.player_tables.run_speed + speed_bonus).max(1);
                        let ((lx, ly), dash_frames) = compute_run_attack_pos(
                            &world.obstacles,
                            &world.traps,
                            &world.toggle_gate_tids,
                            a_world,
                            a_x,
                            a_y,
                            t_x,
                            t_y,
                            run_range,
                            run_speed,
                        );
                        if lx != a_x || ly != a_y {
                            attacker.x = lx;
                            attacker.y = ly;
                            let dash_ms = ((dash_frames * 1000) / 18).clamp(160, 1200) as u32;
                            cast_line = format!(
                                "pcast {attacker_hash} {a_act} {a_dir} {skill_id} {dash_ms} {a_x} {a_y} {lx} {ly} srv\n"
                            );
                            attacker.pending_events.push(format!("ok move {lx} {ly}"));
                        }
                        let delay = dash_frames + d.missle_generate_time(0, base_seed) as u64 + 2;
                        strikes.push(PendingMeleeStrike {
                            acct: attacker_name.to_string(),
                            world_id: a_world,
                            child_skill_id: child.id,
                            skill_lv,
                            target_npc_id: 0,
                            target_player: Some(target_key.clone()),
                            aim_x: t_x,
                            aim_y: t_y,
                            fire_tick: now + delay,
                            seed: base_seed,
                        });
                    }
                    _ => {
                        strikes.push(PendingMeleeStrike {
                            acct: attacker_name.to_string(),
                            world_id: a_world,
                            child_skill_id: child.id,
                            skill_lv,
                            target_npc_id: 0,
                            target_player: Some(target_key.clone()),
                            aim_x: t_x,
                            aim_y: t_y,
                            fire_tick: now + 1,
                            seed: base_seed,
                        });
                    }
                }
                attacker.stat_dirty = true;
                let mut out = String::new();
                flush_pending(attacker, &world.player_tables, &mut out);
                out.push_str(&format!("ok attack {target_hash}\n"));
                push_to_world_others_locked(&accounts, world, "", a_world, &cast_line);
                drop(accounts);
                world.pending_melee.lock().expect("pending_melee").extend(strikes);
                return out;
            }
        }
    }

    // Unified PvP missile path (`#253`): configured missile skills fly through `combat_tick.rs`
    // and emit `mnew`/`mend` identically to PvE, colliding via `pk::can_attack` + `pk::strike`.
    if !is_basic && !is_pure_curse && !is_curse_skill {
        let resolved_missile = sdef
            .filter(|d| d.uses_server_missiles())
            .map(|d| {
                let root = world.root.lock().expect("root");
                d.resolved_at_level(&root, skill_lv)
            })
            .filter(|d| d.uses_server_missiles());
        if let Some(resolved) = resolved_missile {
            let (worn, notices) =
                attacker.stats.abrade_equipped(AbradeKind::Attack, seed ^ 0x4142_5241);
            if worn {
                attacker.inv_dirty = true;
                attacker.pending_msgs.extend(notices);
            }
            let (a_x, a_y, t_x, t_y) = (attacker.x, attacker.y, target.x, target.y);
            let a_world = attacker.world;
            let a_dir = if t_x != a_x || t_y != a_y {
                dir8_from_delta((t_x - a_x) as f32, (t_y - a_y) as f32 * 0.5)
            } else {
                attacker.dir
            };
            attacker.dir = a_dir;
            let a_dur_ms = attacker
                .attack_interval_ms(&world.player_tables, skill_id, now)
                .clamp(180, 1200) as u32;
            let a_act = action_kind_for_skill(&world.player_tables, skill_id);
            let attacker_hash = crate::team::fnv1a(attacker_name);
            let attack_rating = apply_curse_ar_snapshot(attacker.stats.attack_rating_snapshot(), &attacker.status, now);
            let prev_temps =
                [28, 29, 30].map(|k| attacker.stats.task_temps.get(&k).copied().unwrap_or(0));
            let uses_ar = resolved.is_use_ar;
            attacker.stat_dirty = true;
            let mut out = String::new();
            flush_pending(attacker, &world.player_tables, &mut out);
            out.push_str(&format!("ok attack {target_hash}\n"));
            let cast_line = format!(
                "pcast {attacker_hash} {a_act} {a_dir} {skill_id} {a_dur_ms} {a_x} {a_y} {t_x} {t_y} srv\n"
            );
            let cast_delay = skill_release_delay_frames(
                attacker.attack_interval_ms(&world.player_tables, skill_id, now),
            );
            push_to_world_others_locked(&accounts, world, "", a_world, &cast_line);
            drop(accounts);
            spawn_skill_missiles_delayed(
                world,
                attacker_name,
                a_world,
                skill_id,
                a_x,
                a_y,
                a_x,
                a_y,
                t_x,
                t_y,
                None,
                skill_lv,
                &resolved,
                attack_rating,
                seed,
                uses_ar,
                eval.phys_dmg,
                eval.elem_dmg,
                eval.elem,
                &eval,
                prev_temps,
                0,
                cast_delay,
                now,
            );
            return out;
        }
    }

    let blow = crate::pk::Blow {
        eval: &eval,
        attack_rating: apply_curse_ar_snapshot(attacker.stats.attack_rating_snapshot(), &attacker.status, now).with_skill(eval.ar_pct),
        is_melee: if is_basic { skill_id != 2 } else { sdef.map(|d| d.is_melee).unwrap_or(true) },
        // `KNpc::ReceiveDamage`: only `IsUseAR` of the skill decides if the hit is rolled.
        uses_ar: is_basic || sdef.is_some_and(|d| d.is_use_ar),
        now,
        seed,
    };
    let struck = if is_pure_curse {
        target.last_combat_tick = now;
        if target.is_simbot && !attacker.is_simbot {
            target
                .pending_events
                .push(format!("bot_pvp_hit {attacker_name} {now}"));
        }
        Some(crate::combat::HitResult {
            dmg: 0,
            elem: "phys",
            crit: false,
            fatal: false,
            channels: [0; 5],
        })
    } else {
        crate::pk::strike_detailed(&world.player_tables, attacker, attacker_name, target, &target_key, &blow)
    };
    let dmg = struck.map(|r| r.dmg).unwrap_or(0);
    if struck.is_some() && !is_pure_curse && crate::player::roll_skill_exp_gain(seed) {
        let leveled = sdef.and_then(|d| {
            let root = world.root.lock().expect("root");
            let (exp_skill_id, gain) = d.skill_exp_award_at_level(&root, skill_lv);
            attacker.stats.add_skill_exp_with_root(exp_skill_id, gain, &world.player_tables, &root)
        });
        if let Some((new_lv, true)) = leveled {
            attacker
                .pending_msgs
                .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
            attacker.stat_dirty = true;
        }
    }
    let (worn, notices) = attacker.stats.abrade_equipped(AbradeKind::Attack, seed ^ 0x4142_5241);
    if worn {
        attacker.inv_dirty = true;
        attacker.pending_msgs.extend(notices);
    }
    let attacker_hash = crate::team::fnv1a(attacker_name);
    let tname = target.name.clone();
    let thp = target.stats.life;
    let thp_max = target.stats.life_max;
    let t_world = target.world;
    let a_world = attacker.world;
    let t_dead = target.stats.life <= 0;
    let (a_x, a_y, t_x, t_y) = (attacker.x, attacker.y, target.x, target.y);
    let a_dir = if t_x != a_x || t_y != a_y {
        dir8_from_delta((t_x - a_x) as f32, (t_y - a_y) as f32 * 0.5)
    } else {
        attacker.dir
    };
    attacker.dir = a_dir;
    let a_dur_ms = attacker
        .attack_interval_ms(&world.player_tables, skill_id, now)
        .clamp(180, 1200) as u32;
    let a_act = action_kind_for_skill(&world.player_tables, skill_id);
    let t_dir = target.dir;
    let t_hurt = !t_dead && dmg > 0;
    let t_curses_push = if !t_dead {
        let ids = active_visual_state_ids(target, &world.player_tables, now);
        Some(format!("pcurse {target_hash} {}\n", format_curses_field(&ids)))
    } else {
        None
    };
    let curse_pushes = if let Some((ref curse, curse_cells)) = curse_eval {
        let mut npcs = world.npcs.lock().expect("npcs");
        apply_curse_aoe(
            world,
            &mut accounts,
            &mut npcs,
            attacker_name,
            t_world,
            t_x,
            t_y,
            skill_id,
            skill_lv,
            curse,
            curse_cells,
            None,
            Some(target_key.as_str()),
            now,
        )
    } else {
        Vec::new()
    };
    let splashed = if is_curse_skill || is_basic {
        Vec::new()
    } else {
        let cells = sdef.map_or(0, |d| d.aoe_cells());
        crate::pk::splash(&world.player_tables, &mut accounts, attacker_name, &target_key, cells, &blow)
    };
    let is_dead = |accounts: &HashMap<String, Account>, acct: &str| {
        accounts.get(acct).and_then(|a| a.role.as_ref()).is_some_and(|r| r.stats.is_dead())
    };
    // Damage that comes back kills the attacker before the target dies (`KNpc::CalcDamage`).
    let a_dead = is_dead(&accounts, attacker_name);
    if a_dead {
        crate::pk::settle_death(world, &mut accounts, attacker_name, &target_key, now);
    }
    let mut dead = vec![];
    for acct in std::iter::once(&target_key).chain(&splashed) {
        if is_dead(&accounts, acct) {
            crate::pk::settle_death(world, &mut accounts, acct, attacker_name, now);
            dead.push(acct);
        }
    }
    drop(accounts);
    if a_dead {
        run_player_death_script(world, attacker_name, &target_key, now);
    }
    for acct in &dead {
        run_player_death_script(world, acct, attacker_name, now);
    }
    if a_dead || !dead.is_empty() {
        for acct in dead.iter().map(|a| a.as_str()).chain([attacker_name, target_key.as_str()]) {
            save_account_snapshot(world, acct);
        }
    }
    push_to_world_others(
        world,
        "",
        a_world,
        &format!("pcast {attacker_hash} {a_act} {a_dir} {skill_id} {a_dur_ms} {a_x} {a_y} {t_x} {t_y}\n"),
    );
    if t_hurt {
        push_to_world_others(
            world,
            "",
            t_world,
            &format!("pcast {target_hash} hurt {t_dir} 0 260 {t_x} {t_y} {t_x} {t_y}\n"),
        );
    }
    for acct in &dead {
        push_to_world_others(world, "", t_world, &format!("pleave {}\n", crate::team::fnv1a(acct)));
    }
    if let Some(line) = t_curses_push {
        push_to_world_others(world, "", t_world, &line);
    }
    for (cw, cline) in curse_pushes {
        push_to_world_others(world, "", cw, &cline);
    }
    if a_dead {
        push_to_world_others(world, "", a_world, &format!("pleave {attacker_hash}\n"));
    }
    if is_pure_curse {
        format!(
            "msg Bạn đã thi triển bùa chú lên [{tname}]!\nok attack {target_hash}\n"
        )
    } else if let Some(hit_res) = struck {
        let tokens = hit_res.tokens();
        format!(
            "hit {target_hash} {dmg} {thp} {thp_max} {tokens}\nmsg Bạn đã tấn công [{tname}] gây {dmg} sát thương!\nok attack {target_hash}\n"
        )
    } else {
        format!("miss {target_hash}\nok attack {target_hash}\n")
    }
}

/// How far in front of the caster a trap is laid: two cells.
const TRAP_AHEAD: f64 = 64.0;

/// Scene point `dist` px in front of someone who faces `dir` (0 = south, then clockwise).
fn point_ahead(x: i32, y: i32, dir: u8, dist: f64) -> (i32, i32) {
    let (sin, cos) = (dir as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
    // Directions are screen directions, and the screen shows half of a scene `y`.
    let (dx, dy) = (-sin, cos * 2.0);
    let len = dx.hypot(dy);
    (x + (dx / len * dist).round() as i32, y + (dy / len * dist).round() as i32)
}

/// Lays a trap in front of the caster, or at the feet when that spot is blocked. The original
/// (`SKILL_MF_AtFirer`) always uses the feet; the project owner decided otherwise. It needs no target and gives no
/// damage by itself: `tick_missiles` makes it explode when a monster comes near.
/// Targeted ally cast (`cast <skill_id> @<player_id>`, `#716`): supports non-aura learned
/// skills with `TargetAlly = 1` (e.g. `93` Từ Hàng Phổ Độ, `171`, `173`, `178`).
fn cast_on_ally(world: &World, name: &str, skill_id: u16, target_pid: u32) -> String {
    let now = world.frames.load(Ordering::Relaxed);
    let mut accounts = world.accounts.lock().expect("accounts");
    let Some(target_acct) = accounts
        .iter()
        .find(|(acct, a)| a.role.is_some() && crate::team::fnv1a(acct) == target_pid)
        .map(|(acct, _)| acct.clone())
    else {
        return "fail target_not_found\n".to_string();
    };
    let (caster_world, cx, cy, caster_camp, caster_pk, caster_team, lv, sdef_clone, attribs_ordered, cost_type, skill_cost, range) = {
        let Some(role) = accounts.get(name).and_then(|a| a.role.as_ref()) else {
            return "fail enter first\n".to_string();
        };
        if role.stats.is_dead() {
            return "fail player_dead\n".to_string();
        }
        if role.status.is_locked(now) {
            return "fail stunned\n".to_string();
        }
        let lv = role.stats.effective_skill_level(skill_id, &world.player_tables);
        if lv < 1 {
            return "fail skill_not_learned\n".to_string();
        }
        let Some(d) = world.player_tables.skill_def(skill_id) else {
            return "fail unknown_skill\n".to_string();
        };
        if role.stats.fight_state == 0 && !d.peace_can_use {
            return "fail safe_zone\n".to_string();
        }
        if !role.stats.check_skill_req_level(skill_id, &world.player_tables) {
            return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
        }
        if d.is_aura || !d.target_ally {
            return "fail not_ally_skill\n".to_string();
        }
        if let Err(err) = d.check_horse(role.stats.horse) {
            return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
        }
        if let Err(eqt_limit) = d.check_weapon(role.stats.equipped_weapon_code()) {
            return format!(
                "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
                crate::player::weapon_limit_name(eqt_limit)
            );
        }
        let attribs_ordered = skill_attribs_ordered(world, d, lv);
        let (cost_type, skill_cost, range) = {
            let root = world.root.lock().expect("root");
            let (ct, sc) = d.skill_cost_at_level(&root, lv);
            let rng = world.player_tables.skill_range_at_level(&root, skill_id, lv) as f64;
            (ct, sc, rng.max(d.attack_radius as f64))
        };
        if !role.can_pay_skill_cost(cost_type, skill_cost) {
            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
        }
        if let Err(code) = role.check_skill_cadence(skill_id, now) {
            return format!("fail {code}\n");
        }
        (
            role.world,
            role.x,
            role.y,
            role.stats.camp,
            role.stats.pk_mode,
            role.team_id,
            lv,
            d.clone(),
            attribs_ordered,
            cost_type,
            skill_cost,
            range,
        )
    };
    let (target_world, tx, ty) = {
        let Some(target) = accounts.get(&target_acct).and_then(|a| a.role.as_ref()) else {
            return "fail target_not_found\n".to_string();
        };
        if target.world != caster_world || target.stats.is_dead() {
            return "fail target_unavailable\n".to_string();
        }
        if target_acct != name && !crate::aura::is_aura_ally(caster_camp, caster_pk, caster_team, target) {
            return "fail not_ally\n".to_string();
        }
        if target_acct != name && range > 0.0 && scene_dist(cx, cy, target.x, target.y) > range {
            return "fail too_far\n".to_string();
        }
        (target.world, target.x, target.y)
    };

    // Apply effect directly to the target ally.
    let (bonus, frames) = crate::aura::extract_timed_bonus_from_ordered_attrs(&attribs_ordered);
    let heal_val = attribs_ordered
        .iter()
        .find(|(k, _)| k == "lifereplenish_v")
        .map(|(_, v)| *v)
        .unwrap_or_default();
    let msg = {
        let target = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()).expect("checked");
        if skill_id == 93 || (heal_val.0 > 0 && frames == 0) {
            let cell = crate::replenish::cell_of(target_world, tx, ty);
            target.stats.life_replenish.cast(skill_id, lv, &sdef_clone, heal_val, now, cell);
            format!("Thi triển hỗ trợ lên đồng đội, hồi phục {} Sinh lực mỗi nhịp!", heal_val.0)
        } else if frames > 0 && target.stats.apply_skill_state(skill_id, lv, frames) {
            if bonus != crate::player::AuraStateBonus::default() {
                target.stats.set_aura_bonus(skill_id, bonus);
                target.stats.recalc_equip_bonuses(&world.player_tables);
            }
            target.stat_dirty = true;
            "Thi triển võ công hỗ trợ lên đồng đội thành công!".to_string()
        } else {
            return "fail no_effect\n".to_string();
        }
    };

    // Deduct caster cost and commit action/delay timers.
    let caster_stat_line = {
        let role = accounts.get_mut(name).and_then(|a| a.role.as_mut()).expect("checked");
        if !role.try_pay_skill_cost(cost_type, skill_cost) {
            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
        }
        if !role.dev_flags.no_cd {
            let pre_action_frames = role.action_frames(&world.player_tables, skill_id, now).max(0) as u64;
            role.action_ready_frame = now.saturating_add(pre_action_frames);
            let pre_delay_frames = role.stats.skill_delay_frames(&world.player_tables, skill_id);
            if pre_delay_frames > 0 {
                role.skill_next_cast_frame
                    .insert(skill_id, now.saturating_add(pre_delay_frames as u64));
            } else {
                role.skill_next_cast_frame.remove(&skill_id);
            }
        }
        role.stat_dirty = true;
        role.stats.stat_line_with_curse(
            &world.player_tables,
            role.status.curse_walk_speed_p(now),
        )
    };
    let caster_hash = crate::team::fnv1a(name);
    let cdir = accounts.get(name).and_then(|a| a.role.as_ref()).map_or(0, |r| r.dir);
    let cast_line = format!("pcast {caster_hash} magic {cdir} {skill_id} 18 {cx} {cy} {tx} {ty}\n");
    push_to_world_others_locked(&accounts, world, "", caster_world, &cast_line);
    format!("msg {msg}\n{caster_stat_line}ok cast {skill_id} @{target_pid}\n")
}

fn lay_trap(world: &World, name: &str, skill_id: u16) -> String {
    let now = world.frames.load(Ordering::Relaxed);
    let mut accounts = world.accounts.lock().expect("accounts");
    let Some(role) = accounts.get_mut(name).and_then(|a| a.role.as_mut()) else {
        return "fail enter first\n".to_string();
    };
    if role.stats.is_dead() {
        return "fail player_dead\n".to_string();
    }
    if role.status.is_locked(now) {
        return "fail stunned\n".to_string();
    }
    let lv = role.stats.effective_skill_level(skill_id, &world.player_tables);
    if lv < 1 {
        return "fail skill_not_learned\n".to_string();
    }
    let Some(sdef) = world.player_tables.skill_def(skill_id) else {
        return "fail skill_not_learned\n".to_string();
    };
    if role.stats.fight_state == 0 && !sdef.peace_can_use {
        return "fail safe_zone\n".to_string();
    }
    if !role.stats.check_skill_req_level(skill_id, &world.player_tables) {
        return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
    }
    if let Err(err) = sdef.check_horse(role.stats.horse) {
        return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
    }
    if let Err(eqt_limit) = sdef.check_weapon(role.stats.equipped_weapon_code()) {
        return format!(
            "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
            crate::player::weapon_limit_name(eqt_limit)
        );
    }
    let interval_ms = role.attack_interval_ms(&world.player_tables, skill_id, now);
    if let Err(code) = role.check_skill_cadence(skill_id, now) {
        return format!("fail {code}\n");
    }
    let (x, y, world_id, dir) = (role.x, role.y, role.world, role.dir);
    let (tx, ty) = Some(point_ahead(x, y, dir, TRAP_AHEAD))
        .filter(|p| is_walkable_pos(&world.obstacles, world_id, p.0, p.1))
        .unwrap_or((x, y));
    let seed = now ^ ((skill_id as u64) << 12) ^ (x as u64);
    let base_dmg = damage_roll(role.stats.damage_min(), role.stats.damage_max(), seed ^ 0xA55A);
    let (cost_type, skill_cost, resolved, eval_dmg) = {
        let root = world.root.lock().expect("root");
        let (cost_type, skill_cost) = sdef.skill_cost_at_level(&root, lv);
        if !role.can_pay_skill_cost(cost_type, skill_cost) {
            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
        }
        let ev = role.stats.eval_skill_hit(
            &root,
            &world.player_tables,
            Some(sdef),
            skill_id,
            base_dmg,
            lv,
            seed ^ 0x5A5A,
        );
        (cost_type, skill_cost, sdef.resolved_at_level(&root, lv), ev)
    };
    if !role.try_pay_skill_cost(cost_type, skill_cost) {
        return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
    }
    role.commit_skill_timers(&world.player_tables, skill_id, now);
    if role.stats.move_state == MoveState::Sit {
        role.stats.move_state = MoveState::Stand;
    }
    role.last_combat_tick = now;
    role.stat_dirty = true;
    let prev_temps = [28, 29, 30].map(|k| role.stats.task_temps.get(&k).copied().unwrap_or(0));
    let attack_rating = role.stats.attack_rating_snapshot();
    let mut out = String::new();
    flush_pending(role, &world.player_tables, &mut out);
    out.push_str(&format!("ok cast {skill_id}\n"));
    drop(accounts);

    let caster = crate::team::fnv1a(name);
    let act = action_kind_for_skill(&world.player_tables, skill_id);
    let dur_ms = interval_ms.clamp(180, 1200);
    let cast_line =
        format!("pcast {caster} {act} {dir} {skill_id} {dur_ms} {x} {y} {tx} {ty} srv\n");
    push_to_world_others(world, "", world_id, &cast_line);
    spawn_skill_missiles(
        world,
        name,
        world_id,
        skill_id,
        x,
        y,
        tx,
        ty,
        tx,
        ty,
        None,
        lv,
        &resolved,
        attack_rating,
        seed,
        sdef.is_use_ar,
        eval_dmg.phys_dmg,
        eval_dmg.elem_dmg,
        eval_dmg.elem,
        &eval_dmg,
        prev_temps,
        0,
        now,
    );
    out
}

/// `mnew` lines for the traps of the map that the player has just come to, else nothing.
/// `shown` is the map for which this session already has them.
pub(super) fn missed_traps(world: &World, account: Option<&str>, shown: &mut Option<i32>) -> String {
    let here = account.and_then(|name| {
        let accounts = world.accounts.lock().expect("accounts");
        accounts.get(name).and_then(|a| a.role.as_ref()).map(|r| r.world)
    });
    if *shown == here {
        return String::new();
    }
    *shown = here;
    here.map(|w| laid_trap_lines(world, w, world.frames.load(Ordering::Relaxed))).unwrap_or_default()
}

pub(crate) fn command(line: &str, account: &mut Option<String>, session_id: u64, world: &World) -> String {
    let mut parts = line.split_whitespace();
    let Some(verb) = parts.next() else {
        return "fail empty\n".to_string();
    };
    match verb {
        "simbot_swap" => {
            let Some(cur_acct) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(id_str) = parts.next() else {
                return "fail simbot_swap <bot_id>\n".to_string();
            };
            let Ok(bot_id) = id_str.parse::<u32>() else {
                return "fail bad_bot_id\n".to_string();
            };
            let target_key = format!("simbot:{bot_id}");
            let home = world
                .swapped_home
                .lock()
                .expect("swapped_home")
                .get(&session_id)
                .cloned()
                .unwrap_or_else(|| cur_acct.clone());
            let mut accounts = world.accounts.lock().expect("accounts");
            let target_ok = accounts
                .get(&target_key)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| r.is_simbot);
            if !target_ok {
                return "companion_msg Không tìm thấy đồng đội.\nfail companion_not_found\n".to_string();
            }
            if cur_acct != target_key {
                if let Some(prev) = accounts.get_mut(&cur_acct) {
                    if prev.active_session == Some(session_id) {
                        prev.active_session = None;
                    }
                }
                if let Some(next) = accounts.get_mut(&target_key) {
                    next.active_session = Some(session_id);
                }
            }
            let Some(role) = accounts.get(&target_key).and_then(|a| a.role.as_ref()) else {
                return "fail companion_not_found\n".to_string();
            };
            let mut out = format!("companion_swapped {bot_id} {}\n", role.name);
            out.push_str(&format!("warp {} {} {}\n", role.world, role.x, role.y));
            out.push_str(&format!("ok {} {} {} {}\n", role.name, role.world, role.x, role.y));
            out.push_str(&role.stats.stat_line(&world.player_tables));
            out.push_str(&role.stats.skill_lines(&world.player_tables));
            out.push_str("skills_end\n");
            out.push_str(&role.stats.inv_lines());
            out.push_str(&format!("companion_msg Đang điều khiển {} (skill, hành trang, thả đồ đầy đủ).\n", role.name));
            out.push_str(&format!("ok simbot_swap {bot_id}\n"));
            drop(accounts);
            world.swapped_home.lock().expect("swapped_home").insert(session_id, home);
            *account = Some(target_key);
            return out;
        }
        "simbot_unswap" => {
            let Some(home) = world.swapped_home.lock().expect("swapped_home").remove(&session_id) else {
                return "companion_unswapped\nok simbot_unswap\n".to_string();
            };
            let cur_acct = account.clone();
            let mut accounts = world.accounts.lock().expect("accounts");
            if let Some(prev_key) = cur_acct.as_deref() {
                if prev_key != home {
                    if let Some(prev) = accounts.get_mut(prev_key) {
                        if prev.active_session == Some(session_id) {
                            prev.active_session = None;
                        }
                    }
                }
            }
            if let Some(h) = accounts.get_mut(&home) {
                h.active_session = Some(session_id);
            }
            let mut out = String::from("companion_unswapped\n");
            if let Some(role) = accounts.get(&home).and_then(|a| a.role.as_ref()) {
                out.push_str(&format!("warp {} {} {}\n", role.world, role.x, role.y));
                out.push_str(&format!("ok {} {} {} {}\n", role.name, role.world, role.x, role.y));
                out.push_str(&role.stats.stat_line(&world.player_tables));
                out.push_str(&role.stats.skill_lines(&world.player_tables));
                out.push_str("skills_end\n");
                out.push_str(&role.stats.inv_lines());
                out.push_str(&format!("companion_msg Đã về nhân vật chính: {}.\n", role.name));
            }
            out.push_str("ok simbot_unswap\n");
            drop(accounts);
            *account = Some(home);
            return out;
        }
        "login" => {
            let Some(name) = parts.next() else {
                return "fail login <account> <password>\n".to_string();
            };
            let Some(password) = parts.next() else {
                return "fail login <account> <password>\n".to_string();
            };
            let acct_key = name.trim().to_ascii_lowercase();
            if acct_key.is_empty() {
                return "fail login <account> <password>\n".to_string();
            }

            if let Some(goddess) = &world.goddess {
                match goddess.auth_account(&acct_key, password) {
                    Ok((created, _roles)) => {
                        let mut accounts = world.accounts.lock().expect("accounts");
                        let entry = accounts.entry(acct_key.clone()).or_insert_with(|| Account {
                            password: password.to_string(),
                            role: None,
                            active_session: Some(session_id),
                        });
                        if entry.active_session.is_some_and(|s| s != session_id) {
                            return "fail account_online\n".to_string();
                        }
                        entry.password = password.to_string();
                        entry.active_session = Some(session_id);
                        *account = Some(acct_key);
                        return if created { "ok new\n".to_string() } else { "ok\n".to_string() };
                    }
                    Err(ClientError::Remote { code, .. }) => {
                        return format!("fail {code}\n");
                    }
                    Err(ClientError::Transport(err)) => {
                        eprintln!("goddess auth fallback to RAM ({err})");
                    }
                }
            }

            let mut accounts = world.accounts.lock().expect("accounts");
            match accounts.get_mut(&acct_key) {
                Some(existing) if existing.password != password => "fail password\n".to_string(),
                Some(existing) if existing.active_session.is_some_and(|s| s != session_id) => {
                    "fail account_online\n".to_string()
                }
                Some(existing) => {
                    existing.active_session = Some(session_id);
                    *account = Some(acct_key);
                    "ok\n".to_string()
                }
                None => {
                    accounts.insert(
                        acct_key.clone(),
                        Account {
                            password: password.to_string(),
                            role: None,
                            active_session: Some(session_id),
                        },
                    );
                    *account = Some(acct_key);
                    "ok new\n".to_string()
                }
            }
        }
        "roles" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if let Some(goddess) = &world.goddess {
                if let Ok(list) = goddess.get_role_list(&name) {
                    let mut out = String::new();
                    for r in &list {
                        let fac = if r.faction.is_empty() {
                            "none".to_string()
                        } else {
                            r.faction.replace(' ', "_")
                        };
                        out.push_str(&format!(
                            "role {} {} {} {} {}\n",
                            r.name, r.series, r.level, r.world, fac
                        ));
                    }
                    out.push_str(&format!("ok roles {}\n", list.len()));
                    return out;
                }
            }
            let accounts = world.accounts.lock().expect("accounts");
            if let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) {
                let fac = if role.stats.faction.is_empty() {
                    "none".to_string()
                } else {
                    role.stats.faction.replace(' ', "_")
                };
                format!(
                    "role {} {} {} {} {}\nok roles 1\n",
                    role.name, role.stats.series, role.stats.level, role.world, fac
                )
            } else {
                "ok roles 0\n".to_string()
            }
        }
        "token" => {
            let Some(ticket) = parts.next() else {
                return "fail invalid_token\n".to_string();
            };
            let pending = {
                let mut tickets = world.tickets.lock().expect("tickets");
                let now = Instant::now();
                tickets.retain(|_, t| t.expires_at > now);
                tickets.remove(ticket)
            };
            let Some(pending) = pending else {
                return "fail invalid_token\n".to_string();
            };
            let acct_key = pending.account.trim().to_ascii_lowercase();
            let reply = enter_role(world, &acct_key, &pending.role, session_id);
            if reply.starts_with("ok ") {
                *account = Some(acct_key);
            }
            reply
        }
        "enter" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(role_name) = parts.next() else {
                return "fail enter <role name>\n".to_string();
            };
            enter_role(world, &name, role_name, session_id)
        }
        "save" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.save_tx.is_none() {
                return "fail goddess_offline\n".to_string();
            }
            let data = {
                let accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                role.to_role_data(&name)
            };
            match save_role_sync(world, data, false) {
                Ok(()) => "msg Đã lưu dữ liệu nhân vật!\nok save\n".to_string(),
                Err(err) => format!("fail save {}\n", clean_line(&err)),
            }
        }
        // move <x> <y> [stand|walk|run]
        "move" => {
            let (Some(name), Some(x), Some(y)) = (
                account.clone(),
                parts.next().and_then(|v| v.parse::<i32>().ok()),
                parts.next().and_then(|v| v.parse::<i32>().ok()),
            ) else {
                return "fail move <x> <y> [stand|walk|run]\n".to_string();
            };
            let req_state = parts.next().map(MoveState::parse).unwrap_or(MoveState::Stand);
            let req_dir = parts.next().and_then(|v| v.parse::<u8>().ok()).map(|d| d.min(7));
            let (prev_fight, trap_vpath): (i32, Option<String>) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                // Mirrors `KNpc::ProcessState` (`0x0809f6f0`): `m_StunState.nTime > 0` blocks all actions.
                if role.status.is_locked(world.frames.load(Ordering::Relaxed)) {
                    role.stats.move_state = MoveState::Stand;
                    let reply = if (x, y) == (role.x, role.y) { "ok move" } else { "fail stunned" };
                    return format!("{reply} {} {}\n", role.x, role.y);
                }
                if role.is_movement_locked() {
                    // The client still reports its position while a window is open.
                    role.stats.move_state = MoveState::Stand;
                    let reply = if (x, y) == (role.x, role.y) { "ok move" } else { "fail blocked" };
                    return format!("{reply} {} {}\n", role.x, role.y);
                }
                // Anti-cheat: cap effective movement speed by wall-clock time budget.
                // Uses scene units (screen Y scaled by 0.5). Generous slack preserves
                // legitimate client interpolation/jump packets.
                let now_instant = Instant::now();
                let budget_ms = role
                    .last_move_at
                    .map(|t| now_instant.duration_since(t).as_millis().min(5000) as f64)
                    .unwrap_or(1000.0);
                let dist_scene = scene_dist(role.x, role.y, x, y);
                let max_scene = 260.0 + 0.42 * budget_ms;
                if dist_scene > max_scene {
                    role.last_move_at = Some(now_instant);
                    return format!("fail speed_hack {} {}\n", role.x, role.y);
                }
                role.last_move_at = Some(now_instant);
                let prev_fight = role.stats.fight_state;
                role.stats.move_state =
                    if req_state == MoveState::Run && role.stats.fight_state != 0 && role.stats.stamina <= 0 {
                        MoveState::Walk
                    } else {
                        req_state
                    };
                // A region with no file is empty: treat it as blocked. Inside
                // a loaded region check both obstacle kind and half-diagonal shape.
                let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(x, y);
                let free = world
                    .obstacles
                    .get(&(role.world, rx, ry))
                    .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy));
                if !free || (x - role.x).abs() > 1200 || (y - role.y).abs() > 2400 {
                    return format!("fail blocked {} {}\n", role.x, role.y);
                }
                let old_x = role.x;
                let old_y = role.y;
                role.x = x;
                role.y = y;
                if let Some(d) = req_dir {
                    role.dir = d;
                } else if x != old_x || y != old_y {
                    role.dir = dir8_from_delta((x - old_x) as f32, (y - old_y) as f32 * 0.5);
                }
                if x != old_x || y != old_y {
                    let now = world.frames.load(Ordering::Relaxed);
                    let abrade_seed = now ^ ((x as u64) << 16) ^ (y as u64) ^ 0x4D4F_5645;
                    let (abraded, notices) = role.stats.abrade_equipped(AbradeKind::Move, abrade_seed);
                    if abraded {
                        role.inv_dirty = true;
                        role.pending_msgs.extend(notices);
                    }
                }

                let has_safe_zone = world.safe_zones.contains_key(&role.world);
                let cleared_static = world
                    .cleared_trap_worlds
                    .lock()
                    .expect("cleared_trap_worlds")
                    .contains(&role.world);
                let dyn_traps = world.dynamic_traps.lock().expect("dynamic_traps");
                let lookup_trap = |w: i32, gx: i32, gy: i32| -> Option<u32> {
                    if let Some(&tid) = dyn_traps.get(&(w, gx, gy)) {
                        return Some(tid);
                    }
                    if !cleared_static {
                        return world.traps.get(&(w, gx, gy)).copied();
                    }
                    None
                };
                let steps = ((x - old_x).abs().max((y - old_y).abs()) / 16).max(1);
                let mut hit_trap: Option<u32> = None;
                for i in 0..=steps {
                    let sx = old_x + (x - old_x) * i / steps;
                    let sy = old_y + (y - old_y) * i / steps;
                    if let Some(tid) = lookup_trap(role.world, sx.div_euclid(32), sy.div_euclid(32)) {
                        if has_safe_zone && world.toggle_gate_tids.contains(&tid) {
                            continue;
                        }
                        hit_trap = Some(tid);
                        break;
                    }
                }
                // Many indoor doorway traps (e.g. Wudu Zongzhai, Shaolin halls) sit on
                // obstacle-blocked threshold cells; trigger them when the player walks up adjacent.
                if hit_trap.is_none() && (x != old_x || y != old_y) {
                    let gx = x.div_euclid(32);
                    let gy = y.div_euclid(32);
                    'adj: for (dx, dy) in [
                        (-1, 0), (1, 0), (0, -1), (0, 1),
                        (-1, -1), (1, -1), (-1, 1), (1, 1),
                    ] {
                        let nx = gx + dx;
                        let ny = gy + dy;
                        let Some(tid) = lookup_trap(role.world, nx, ny) else {
                            continue;
                        };
                        if has_safe_zone && world.toggle_gate_tids.contains(&tid) {
                            continue;
                        }
                        let ((nrx, nry), ncell) = jx_data::locate(nx * 32 + 16, ny * 32 + 16);
                        let is_blocked_trap = world
                            .obstacles
                            .get(&(role.world, nrx, nry))
                            .is_none_or(|g| jx_data::is_blocked(g, ncell));
                        if is_blocked_trap {
                            hit_trap = Some(tid);
                            break 'adj;
                        }
                    }
                }
                drop(dyn_traps);
                let vpath = if let Some(tid) = hit_trap {
                    if tid != role.last_trap_id {
                        role.last_trap_id = tid;
                        world
                            .dynamic_trap_scripts
                            .lock()
                            .expect("dynamic_trap_scripts")
                            .get(&tid)
                            .cloned()
                            .or_else(|| world.trap_scripts.get(&tid).cloned())
                    } else {
                        None
                    }
                } else {
                    role.last_trap_id = 0;
                    None
                };
                (prev_fight, vpath)
            };

            let trap_result = trap_vpath
                .as_ref()
                .and_then(|vp| run_role_script(world, &name, vp, "main").ok());

            let (out, other_deliveries, left_world) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let mut out = String::new();
                let mut tr_prev_world = role.world;
                let mut tr_prev_fight = role.stats.fight_state;
                let mut trap_others = Vec::new();
                let mut trap_fight_state_set = false;
                if let Some((outcome, snap)) = trap_result {
                    tr_prev_world = role.world;
                    tr_prev_fight = role.stats.fight_state;
                    trap_fight_state_set = outcome.fight_state_set;
                    let keep_move = role.stats.move_state;
                    role.world = snap.world;
                    role.x = snap.x;
                    role.y = snap.y;
                    role.stats = snap.stats;
                    role.stats.move_state = keep_move;
                    trap_others = snap.others;
                    if outcome.warped.is_some() {
                        role.last_trap_id = 0;
                    }
                    for m in outcome.messages {
                        out.push_str(&format!("msg {}\n", clean_line(&m)));
                    }
                    if let Some((w, mut wx, mut wy)) = outcome.warped {
                        if wx == 0 && wy == 0 {
                            let (rw, rx, ry) = world.resolve_revive_pos(w, role.stats.rev_pos.1, 53);
                            role.world = rw;
                            role.x = rx;
                            role.y = ry;
                            wx = rx;
                            wy = ry;
                        }
                        out.push_str(&format!("warp {w} {wx} {wy}\n"));
                        out.push_str(&world.modules.status_lines(role));
                    }
                    if let Some(dialog) = outcome.dialog {
                        let script = trap_vpath.clone().unwrap_or_default();
                        match dialog {
                            LuaDialog::Talk { pages, callback } => {
                                if let Some(first) = pages.first().cloned() {
                                    let opt_label = if pages.len() == 1 && callback.is_empty() {
                                        "Xác nhận"
                                    } else {
                                        "Tiếp tục đối thoại"
                                    };
                                    role.dialog = Some(ActiveDialog::Talk {
                                        script,
                                        pages,
                                        cursor: 0,
                                        callback,
                                    });
                                    out.push_str(&format!(
                                        "dlg_text {}\ndlg_opt 0 {opt_label}\ndlg_end\n",
                                        escape_dlg_text(&first)
                                    ));
                                }
                            }
                            LuaDialog::Select { text, options } => {
                                out.push_str(&format!("dlg_text {}\n", escape_dlg_text(&text)));
                                if options.is_empty() {
                                    out.push_str("dlg_opt 0 Xác nhận\n");
                                } else {
                                    for (i, (label, _)) in options.iter().enumerate() {
                                        out.push_str(&format!("dlg_opt {i} {}\n", clean_line(label)));
                                    }
                                }
                                out.push_str("dlg_end\n");
                                role.dialog = Some(ActiveDialog::Select { script, options });
                            }
                            LuaDialog::Prise { text, options } => {
                                out.push_str(&format!("dlg_text {}\n", escape_dlg_text(&text)));
                                if options.is_empty() {
                                    out.push_str("dlg_opt 0 Xác nhận\n");
                                } else {
                                    for (i, (label, _, _)) in options.iter().enumerate() {
                                        out.push_str(&format!("dlg_opt {i} {}\n", clean_line(label)));
                                    }
                                }
                                out.push_str("dlg_end\n");
                                let sel_opts = options.into_iter().map(|(l, cb, _)| (l, cb)).collect();
                                role.dialog = Some(ActiveDialog::Select {
                                    script,
                                    options: sel_opts,
                                });
                            }
                        }
                    }
                }
                if !trap_fight_state_set {
                    let _ = sync_world_transition_fight_state(&world.safe_zones, tr_prev_world, tr_prev_fight, role);
                }
                if role.stats.fight_state != 0 {
                    role.open_ktc = false;
                }
                if role.open_box_at.is_some() && !role.is_near_open_box() {
                    role.open_box_at = None;
                }
                if role.open_shop_at.is_some() && !role.is_near_open_shop() {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                }
                if role.stats.fight_state != prev_fight {
                    if role.stats.fight_state != 0 {
                        out.push_str("msg Bạn đã rời khu an toàn trong thành (Chiến đấu — chạy sẽ tiêu hao thể lực).\n");
                    } else {
                        out.push_str("msg Bạn đã vào khu an toàn trong thành (Phi chiến đấu — không thể chiến đấu, chạy không tốn thể lực).\n");
                    }
                }
                let fx = role.x;
                let fy = role.y;
                let fworld = role.world;
                let fdir = role.dir;
                let fstate = match role.stats.move_state {
                    MoveState::Run => "run",
                    MoveState::Walk => "walk",
                    MoveState::Sit => "sit",
                    MoveState::Stand => "stand",
                };
                let feff_rs = role.stats.run_speed + if role.stats.horse { 6 } else { 0 };
                out.push_str(&role.stats.stat_line(&world.player_tables));
                role.stat_dirty = false;
                flush_pending(role, &world.player_tables, &mut out);
                out.push_str(&format!("ok move {fx} {fy}\n"));
                let self_hash = crate::team::fnv1a(&name);
                let push_line = format!("pmove {self_hash} {fx} {fy} {fstate} {feff_rs} {fdir}\n");
                let map_changed = fworld != tr_prev_world;
                if map_changed {
                    world.modules.on_map_change(world, &mut accounts, &name);
                }
                let other_deliveries = if let Some(vp) = trap_vpath.as_deref() {
                    apply_other_script_players_locked(world, &mut accounts, vp, trap_others)
                } else {
                    Vec::new()
                };
                push_to_world_others_locked(&accounts, world, &name, fworld, &push_line);
                (out, other_deliveries, map_changed.then_some(tr_prev_world))
            };
            deliver_other_script_players(world, other_deliveries);
            if let Some(lw) = left_world {
                let now = world.frames.load(Ordering::Relaxed);
                trigger_mission_on_leave_world(world, &name, lw, now);
                save_account_snapshot(world, &name);
            }
            out
        }
        "stats" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            role.stat_dirty = false;
            format!(
                "{}{}ok stats\n",
                role.stats.stat_line(&world.player_tables),
                role.stats.lead_line(&world.player_tables)
            )
        }
        "skills" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                return "fail enter first\n".to_string();
            };
            format!("{}ok skills\n", role.stats.skill_lines(&world.player_tables))
        }
        "addstat" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(kind) = parts.next().and_then(StatKind::parse) else {
                return "fail addstat <str|dex|vit|eng> [amount]\n".to_string();
            };
            let amount = parts.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(1);
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                match role.stats.add_stat(kind, amount, &world.player_tables) {
                    Ok(()) => format!("{}ok addstat\n", role.stats.stat_line(&world.player_tables)),
                    Err(reason) => return format!("fail {reason}\n"),
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "addskill" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(skill_id) = parts.next().and_then(|v| v.parse::<u16>().ok()) else {
                return "fail addskill <id>\n".to_string();
            };
            let fill = matches!(parts.next(), Some("fill"));
            let level_up_script = world
                .player_tables
                .skill_def(skill_id)
                .map(|d| d.level_up_script.clone())
                .unwrap_or_default();
            let (reply, should_save) = if fill {
                let mut last_ok: Option<String> = None;
                let mut first_fail: Option<String> = None;
                for _ in 0..200 {
                    let (r, ok) = if !level_up_script.is_empty() {
                        add_skill_with_script(world, &name, skill_id, &level_up_script)
                    } else {
                        let mut accounts = world.accounts.lock().expect("accounts");
                        let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                            return "fail enter first\n".to_string();
                        };
                        match role.stats.add_skill(skill_id, &world.player_tables) {
                            Ok(_) => (
                                format!(
                                    "{}{}ok addskill {skill_id}\n",
                                    role.stats.stat_line(&world.player_tables),
                                    role.stats.skill_lines(&world.player_tables)
                                ),
                                true,
                            ),
                            Err(reason) => (format!("fail {reason}\n"), false),
                        }
                    };
                    if ok {
                        last_ok = Some(r);
                    } else {
                        if first_fail.is_none() {
                            first_fail = Some(r);
                        }
                        break;
                    }
                }
                match last_ok {
                    Some(r) => (r, true),
                    None => (first_fail.unwrap_or_else(|| "fail cannot_add\n".to_string()), false),
                }
            } else if !level_up_script.is_empty() {
                add_skill_with_script(world, &name, skill_id, &level_up_script)
            } else {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                match role.stats.add_skill(skill_id, &world.player_tables) {
                    Ok(_) => (
                        format!(
                            "{}{}ok addskill {skill_id}\n",
                            role.stats.stat_line(&world.player_tables),
                            role.stats.skill_lines(&world.player_tables)
                        ),
                        true,
                    ),
                    Err(reason) => return format!("fail {reason}\n"),
                }
            };
            if should_save {
                save_account_snapshot(world, &name);
            }
            reply
        }
        "pk" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let arg = parts.next().and_then(|v| v.parse::<u8>().ok());
            let now_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let (out, pworld, pnext) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.forbid_change_pk {
                    return "msg Hiện tại không thể thay đổi trạng thái PK!\nfail pk_forbidden\n".to_string();
                }
                let cur = role.stats.pk_mode;
                let next = match arg {
                    Some(m) if m <= 2 => m,
                    _ => (cur + 1) % 3,
                };
                if cur != 0 && next == 0 && role.stats.fight_state != 0 {
                    if let Some(switched_at) = role.pk_switch_at {
                        let elapsed = now_secs.saturating_sub(switched_at);
                        if elapsed < 180 {
                            let remain = 180 - elapsed;
                            return format!(
                                "msg Cần chờ thêm {remain} giây nữa mới có thể chuyển về Luyện công ở khu vực chiến đấu!\nfail pk_cooldown {remain}\n"
                            );
                        }
                    }
                }
                if next != 0 {
                    let pct = crate::pk::exp_percent(role.stats.exp, role.stats.next_exp);
                    if pct <= world.player_tables.pk.not_fight_exp_pct {
                        return format!(
                            "msg Kinh nghiệm âm quá mức ({pct}%), không thể chuyển sang Chiến đấu hay Đồ sát!\nfail exp_too_low\n"
                        );
                    }
                }
                if cur == 0 && next != 0 {
                    role.pk_switch_at = Some(now_secs);
                } else if next == 0 {
                    role.pk_switch_at = None;
                }
                role.stats.pk_mode = next;
                role.stat_dirty = false;
                let label = match next {
                    0 => "Luyện công",
                    1 => "Chiến đấu",
                    _ => "Đồ sát",
                };
                (
                    format!(
                        "msg Đã chuyển sang chế độ {label}.\n{}ok pk {next}\n",
                        role.stats.stat_line(&world.player_tables)
                    ),
                    role.world,
                    next,
                )
            };
            let self_hash = crate::team::fnv1a(&name);
            push_to_world_others(world, &name, pworld, &format!("ppk {self_hash} {pnext}\n"));
            save_account_snapshot(world, &name);
            out
        }
        "pk_revenge" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(hash) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail pk_revenge <player_id>\n".to_string();
            };
            let now = world.frames.load(Ordering::Relaxed);
            let mut accounts = world.accounts.lock().expect("accounts");
            let aim = accounts
                .iter()
                .find(|(k, a)| a.role.is_some() && crate::team::fnv1a(k) == hash)
                .map(|(k, _)| k.clone())
                .unwrap_or_default();
            if let Some(me) = accounts.get(&name).and_then(|a| a.role.as_ref()) {
                let pct = crate::pk::exp_percent(me.stats.exp, me.stats.next_exp);
                if pct <= world.player_tables.pk.not_enmity_exp_pct {
                    return format!(
                        "msg Kinh nghiệm âm quá mức ({pct}%), không thể mở cừu sát!\nfail exp_too_low\n"
                    );
                }
            }
            if let Err(msg) = crate::pk::open_revenge(&mut accounts, &name, &aim, now) {
                return format!("msg {msg}\nfail pk_revenge\n");
            }
            let mut out = String::new();
            if let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                flush_pending(role, &world.player_tables, &mut out);
            }
            out.push_str("ok pk_revenge\n");
            out
        }
        "addexp" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let amount = parts.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(100);
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                role.stats.cash = role.stats.cash.saturating_add(50);
                let levels = role.stats.add_exp(amount, &world.player_tables);
                format!(
                    "{}{}ok addexp {levels}\n",
                    role.stats.stat_line(&world.player_tables),
                    world.modules.status_lines(role)
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
        // jump <tx> <ty> [skill_id]  (210 Khinh Công, 710 Mê Ảnh Tung)
        // Skill 40 (Đoạn Hồn Thích) is handled as a single `attack` command (`DoRunAttack`).
        "jump" => {
            let (Some(name), Some(tx), Some(ty)) = (
                account.clone(),
                parts.next().and_then(|v| v.parse::<i32>().ok()),
                parts.next().and_then(|v| v.parse::<i32>().ok()),
            ) else {
                return "fail jump <tx> <ty>\n".to_string();
            };
            let raw_skill_id = parts.next().and_then(|v| v.parse::<u16>().ok());
            if raw_skill_id == Some(40) {
                return "fail invalid_skill\n".to_string();
            }
            let skill_id = raw_skill_id
                .filter(|&id| matches!(id, 210 | 710))
                .unwrap_or(210);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            if role.stats.is_dead() {
                return "fail player_dead\n".to_string();
            }
            if role.is_movement_locked() {
                return format!("fail blocked {} {}\n", role.x, role.y);
            }
            if role.stats.have_magic(skill_id) < 1 {
                return "fail skill_not_learned\n".to_string();
            }
            let Some(d) = world.player_tables.skill_def(skill_id) else {
                return "fail unknown_skill\n".to_string();
            };
            if let Err(err) = d.check_horse(role.stats.horse) {
                return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
            }
            let lv = role.stats.effective_skill_level(skill_id, &world.player_tables);
            let (cost_type, skill_cost) = {
                let root = world.root.lock().expect("root");
                d.skill_cost_at_level(&root, lv)
            };
            if !role.can_pay_skill_cost(cost_type, skill_cost) {
                return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
            }
            let Some((lx, ly)) = compute_jump_pos(
                &world.obstacles,
                &world.traps,
                &world.toggle_gate_tids,
                role.world,
                role.x,
                role.y,
                tx,
                ty,
            ) else {
                return format!("fail blocked {} {}\n", role.x, role.y);
            };
            let sx = role.x;
            let sy = role.y;
            let fworld = role.world;
            if !role.try_pay_skill_cost(cost_type, skill_cost) {
                return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
            }
            if role.stats.move_state == MoveState::Sit {
                role.stats.move_state = MoveState::Stand;
            }
            role.x = lx;
            role.y = ly;
            let dx = (lx - sx) as f32;
            let dy_s = (ly - sy) as f32 * 0.5;
            let dist = ((lx - sx) as f32).hypot((ly - sy) as f32);
            let dir = dir8_from_delta(dx, dy_s);
            role.dir = dir;
            let (dur_ms, peak_h) = if skill_id == 710 {
                (((dist / 2600.0).clamp(0.08, 0.14) * 1000.0) as u32, 0)
            } else {
                (
                    ((dist / (12.0 * 18.0)).clamp(0.28, 0.72) * 1000.0) as u32,
                    (dist * 0.24).clamp(26.0, 92.0) as i32,
                )
            };
            let mut out = String::new();
            if let Some(zone_msg) = sync_zone_fight_state(&world.safe_zones, role) {
                out.push_str(&format!("msg {zone_msg}\n"));
            }
            out.push_str(&role.stats.stat_line(&world.player_tables));
            role.stat_dirty = false;
            flush_pending(role, &world.player_tables, &mut out);
            out.push_str(&format!("ok jump {lx} {ly}\n"));
            let self_hash = crate::team::fnv1a(&name);
            let push_line = format!("pjump {self_hash} {sx} {sy} {lx} {ly} {dur_ms} {peak_h} {dir}\n");
            push_to_world_others_locked(&accounts, world, &name, fworld, &push_line);
            out
        }
        // talk <npc_id>
        "talk" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(npc_id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail talk <npc_id>\n".to_string();
            };
            let script = {
                let accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                let npcs = world.npcs.lock().expect("npcs");
                let Some(npc) = npcs.iter().find(|n| n.id == npc_id && n.world == role.world) else {
                    return "fail no_npc\n".to_string();
                };
                if npc.kind != 3 {
                    return "fail not_talker\n".to_string();
                }
                if scene_dist(npc.x, npc.y, role.x, role.y) > 400.0 {
                    return "fail too_far\n".to_string();
                }
                if npc.script.is_empty() && npc.name.trim() == "Dã Tẩu" {
                    r"\script\global\seasonnpc.lua".to_string()
                } else if npc.script.is_empty() {
                    let greeting = format!("{} : Xin chào thiếu hiệp! Chúc hành tẩu giang hồ bình an.", npc.name);
                    return format!(
                        "dlg_text {}\ndlg_opt 0 Xác nhận\ndlg_end\nok talk\n",
                        escape_dlg_text(&greeting)
                    );
                } else {
                    npc.script.clone()
                }
            };
            let (outcome, snap) = match run_role_script(world, &name, &script, "main") {
                Ok(r) => r,
                Err(e) => return format!("fail lua {}\n", clean_line(&e)),
            };
            let (out, other_deliveries) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let prev_world = role.world;
                let prev_fight = role.stats.fight_state;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stats = snap.stats;
                let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
                let mut out = String::new();
                emit_script_outcome(
                    script.clone(),
                    outcome,
                    role,
                    &world.player_tables,
                    &world.root,
                    &world.modules,
                    &world.item_catalog,
                    &world.next_uid,
                    &mut out,
                );
                if prev_world != role.world {
                    world.modules.on_map_change(world, &mut accounts, &name);
                }
                out.push_str("ok talk\n");
                let deliveries =
                    apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
                (out, deliveries)
            };
            deliver_other_script_players(world, other_deliveries);
            save_account_snapshot(world, &name);
            out
        }
        // useobj <obj_id>
        "useobj" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(obj_id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail useobj <obj_id>\n".to_string();
            };
            let script = {
                let accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                let Some(obj) = world.objs_of(role.world).find(|o| o.id == obj_id) else {
                    return "fail no_obj\n".to_string();
                };
                if scene_dist(obj.x, obj.y, role.x, role.y) > 400.0 {
                    return "fail too_far\n".to_string();
                }
                if obj.script.is_empty() {
                    return "ok useobj\n".to_string();
                }
                obj.script.clone()
            };
            let (outcome, snap) = match run_role_script(world, &name, &script, "main") {
                Ok(r) => r,
                Err(e) => return format!("fail lua {}\n", clean_line(&e)),
            };
            let (out, other_deliveries) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let prev_world = role.world;
                let prev_fight = role.stats.fight_state;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stats = snap.stats;
                let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
                let mut out = String::new();
                emit_script_outcome(
                    script.clone(),
                    outcome,
                    role,
                    &world.player_tables,
                    &world.root,
                    &world.modules,
                    &world.item_catalog,
                    &world.next_uid,
                    &mut out,
                );
                out.push_str("ok useobj\n");
                if prev_world != role.world {
                    world.modules.on_map_change(world, &mut accounts, &name);
                }
                let deliveries =
                    apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
                (out, deliveries)
            };
            deliver_other_script_players(world, other_deliveries);
            save_account_snapshot(world, &name);
            out
        }
        // choose <idx>
        "choose" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(idx) = parts.next().and_then(|v| v.parse::<usize>().ok()) else {
                return "fail choose <idx>\n".to_string();
            };
            let action = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(record) = accounts.get_mut(&name) else {
                    return "fail enter first\n".to_string();
                };
                let active = record.active_session == Some(session_id);
                let Some(role) = record.role.as_mut() else {
                    return "fail enter first\n".to_string();
                };
                match role.dialog.take() {
                    None | Some(ActiveDialog::GiveItem { .. }) | Some(ActiveDialog::AskNumber { .. }) => {
                        return "dlg_close\nok choose\n".to_string()
                    }
                    Some(ActiveDialog::Module(dialog)) => {
                        drop(accounts);
                        let choice = crate::module::Choice { account: &name, data: dialog.data, index: idx, active };
                        return world.modules.choose(world, dialog.module, choice);
                    }
                    Some(ActiveDialog::Talk {
                        script,
                        pages,
                        cursor,
                        callback,
                    }) => {
                        if cursor + 1 < pages.len() {
                            let next_cur = cursor + 1;
                            let text = pages[next_cur].clone();
                            let opt_label = if next_cur + 1 >= pages.len() && callback.is_empty() {
                                "Xác nhận"
                            } else {
                                "Tiếp tục đối thoại"
                            };
                            role.dialog = Some(ActiveDialog::Talk {
                                script,
                                pages,
                                cursor: next_cur,
                                callback,
                            });
                            return format!(
                                "dlg_text {}\ndlg_opt 0 {opt_label}\ndlg_end\nok choose\n",
                                escape_dlg_text(&text)
                            );
                        } else if !callback.is_empty() {
                            Some((script, callback))
                        } else {
                            None
                        }
                    }
                    Some(ActiveDialog::Select { script, options }) => {
                        if let Some((_, cb)) = options.get(idx) {
                            if !cb.is_empty() {
                                Some((script, cb.clone()))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                }
            };
            let Some((script, cb)) = action else {
                return "dlg_close\nok choose\n".to_string();
            };
            let (outcome, snap) = match run_role_script_arg(world, &name, &script, &cb, idx as i64) {
                Ok(r) => r,
                Err(e) => return format!("fail lua {}\n", clean_line(&e)),
            };
            let (out, other_deliveries) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let prev_world = role.world;
                let prev_fight = role.stats.fight_state;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stats = snap.stats;
                let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
                let mut out = String::new();
                emit_script_outcome(
                    script.clone(),
                    outcome,
                    role,
                    &world.player_tables,
                    &world.root,
                    &world.modules,
                    &world.item_catalog,
                    &world.next_uid,
                    &mut out,
                );
                out.push_str("ok choose\n");
                if prev_world != role.world {
                    world.modules.on_map_change(world, &mut accounts, &name);
                }
                let deliveries =
                    apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
                (out, deliveries)
            };
            deliver_other_script_players(world, other_deliveries);
            save_account_snapshot(world, &name);
            out
        }
        // attack <npc_id> [skill_id]
        "cast" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(skill_id) = parts.next().and_then(|v| v.parse::<u16>().ok()) else {
                return "fail cast <skill_id>\n".to_string();
            };
            let arg1 = parts.next();
            let arg2 = parts.next();
            let (target_player_id, ground_xy) = match (arg1, arg2) {
                (Some(tok), None) if tok.starts_with('@') => match tok[1..].parse::<u32>() {
                    Ok(pid) => (Some(pid), None),
                    Err(_) => return "fail bad_target\n".to_string(),
                },
                (Some(xs), Some(ys)) => match (xs.parse::<i32>(), ys.parse::<i32>()) {
                    (Ok(x), Ok(y)) => (None, Some((x, y))),
                    _ => return "fail bad_coords\n".to_string(),
                },
                (None, None) => (None, None),
                _ => return "fail bad_coords\n".to_string(),
            };
            if let Some(target_pid) = target_player_id {
                return cast_on_ally(world, &name, skill_id, target_pid);
            }
            if world.player_tables.is_trap_skill(skill_id) {
                return lay_trap(world, &name, skill_id);
            }
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(sdef_ref) = world.player_tables.skill_def(skill_id) else {
                return "fail unknown_skill\n".to_string();
            };
            let sdef = Some(sdef_ref);
            let (lv, targeted_player) = {
                let Some(caster_ref) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                if caster_ref.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                if caster_ref.status.is_locked(world.frames.load(Ordering::Relaxed)) {
                    return "fail stunned\n".to_string();
                }
                if caster_ref.stats.fight_state == 0 && !sdef_ref.peace_can_use {
                    return "fail safe_zone\n".to_string();
                }
                let lv = caster_ref.stats.effective_skill_level(skill_id, &world.player_tables);
                if lv < 1 {
                    return "fail skill_not_learned\n".to_string();
                }
                if !caster_ref.stats.check_skill_req_level(skill_id, &world.player_tables) {
                    return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
                }
                if let Err(err) = sdef_ref.check_horse(caster_ref.stats.horse) {
                    return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
                }
                if let Err(eqt_limit) = sdef_ref.check_weapon(caster_ref.stats.equipped_weapon_code()) {
                    return format!(
                        "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
                        crate::player::weapon_limit_name(eqt_limit)
                    );
                }
                if ground_xy.is_some() {
                    if let Err(err) = sdef_ref.check_target(crate::player::SkillTarget::Coord) {
                        return format!("fail {}\n", err.code());
                    }
                }
                // `KSkill::CanCastSkill` (`0x08101010`) + `KNpcSet::GetRelation` (`0x080b63d0`):
                // validate targeted player (`cast <skill_id> @<player_id>`) before paying cost or timers.
                let targeted = if let Some(pid) = target_player_id {
                    if sdef_ref.is_aura {
                        return "fail invalid_target\n".to_string();
                    }
                    if sdef_ref.is_passive() {
                        return "fail unsupported_skill\n".to_string();
                    }
                    let found = accounts.iter().find_map(|(acct_k, acc)| {
                        if crate::team::fnv1a(acct_k) != pid {
                            return None;
                        }
                        let r = acc.role.as_ref()?;
                        if r.world != caster_ref.world || r.stats.is_dead() {
                            return None;
                        }
                        let rel = if acct_k == &name {
                            crate::player::SkillRelation::Self_
                        } else {
                            match crate::pk::relation(caster_ref, r, acct_k) {
                                crate::pk::Relation::Ally => crate::player::SkillRelation::Ally,
                                crate::pk::Relation::Enemy => crate::player::SkillRelation::Enemy,
                                crate::pk::Relation::None => crate::player::SkillRelation::None,
                            }
                        };
                        Some((acct_k.clone(), r.x, r.y, rel))
                    });
                    let Some((t_acct, tx, ty, rel)) = found else {
                        return "fail no_target\n".to_string();
                    };
                    if let Err(err) = sdef_ref.check_target(crate::player::SkillTarget::Entity {
                        is_player: true,
                        is_dialoger: false,
                        relation: rel,
                    }) {
                        return format!("fail {}\n", err.code());
                    }
                    if t_acct != name && sdef_ref.checks_cast_range(true) {
                        let max_range = {
                            let root = world.root.lock().expect("root");
                            world.player_tables.skill_range_at_level(&root, skill_id, lv) as f64
                        };
                        if scene_dist(caster_ref.x, caster_ref.y, tx, ty) > max_range {
                            return "fail too_far\n".to_string();
                        }
                    }
                    Some((t_acct, tx, ty))
                } else {
                    None
                };
                (lv, targeted)
            };
            let attribs_ordered = skill_attribs_ordered(world, sdef_ref, lv);
            let attribs: HashMap<String, (i32, i32, i32)> = attribs_ordered.iter().cloned().collect();
            let (cost_type, skill_cost) = {
                let root = world.root.lock().expect("root");
                sdef_ref.skill_cost_at_level(&root, lv)
            };
            {
                let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.can_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
            }
            if let (Some((tx, ty)), Some(d)) = (ground_xy, sdef.filter(|d| d.skill_style == 1 && d.missles_form == 11)) {
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                // Free ground-cast `DoRunAttack` (`0x0809b9c0`, e.g. skill 40 Đoạn Hồn Thích):
                // dashes toward cursor coordinates up to `skill_attackradius`, obeying ground collision.
                if role.stats.fight_state == 0 && !d.peace_can_use {
                    return "fail safe_zone\n".to_string();
                }
                let now = world.frames.load(Ordering::Relaxed);
                if let Err(code) = role.check_skill_cadence(skill_id, now) {
                    return format!("fail {code}\n");
                }
                let (speed_bonus, run_range) = {
                    let root = world.root.lock().expect("root");
                    (
                        d.run_attack_speed_bonus(&root, lv),
                        world.player_tables.skill_range_at_level(&root, skill_id, lv) as f64,
                    )
                };
                let (cx, cy, cworld) = (role.x, role.y, role.world);
                let run_speed = (world.player_tables.run_speed + speed_bonus).max(1);
                let ((lx, ly), dash_frames) = compute_run_attack_pos_with_margin(
                    &world.obstacles,
                    &world.traps,
                    &world.toggle_gate_tids,
                    cworld,
                    cx,
                    cy,
                    tx,
                    ty,
                    run_range,
                    run_speed,
                    0.0,
                );
                let cdir = if lx != cx || ly != cy {
                    dir8_from_delta((lx - cx) as f32, (ly - cy) as f32 * 0.5)
                } else if tx != cx || ty != cy {
                    dir8_from_delta((tx - cx) as f32, (ty - cy) as f32 * 0.5)
                } else {
                    role.dir
                };
                if !role.try_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
                role.commit_skill_timers(&world.player_tables, skill_id, now);
                let abrade_seed = now ^ ((skill_id as u64) << 12) ^ (lx as u64) ^ 0x4142_5241;
                let (worn, notices) = role.stats.abrade_equipped(AbradeKind::Attack, abrade_seed);
                if worn {
                    role.inv_dirty = true;
                    role.pending_msgs.extend(notices);
                }
                role.dir = cdir;
                role.x = lx;
                role.y = ly;
                if role.stats.move_state == MoveState::Sit {
                    role.stats.move_state = MoveState::Stand;
                }
                role.last_combat_tick = now;
                role.stat_dirty = true;
                let mut out = String::new();
                if lx != cx || ly != cy {
                    role.pending_events.push(format!("ok move {lx} {ly}"));
                }
                flush_pending(role, &world.player_tables, &mut out);
                out.push_str(&format!(
                    "{}ok cast {skill_id}\n",
                    role.stats.stat_line(&world.player_tables)
                ));
                let caster_hash = crate::team::fnv1a(&name);
                let aact = action_kind_for_skill(&world.player_tables, skill_id);
                let dash_ms = ((dash_frames * 1000) / 18).clamp(160, 1200) as u32;
                let cast_line = format!(
                    "pcast {caster_hash} {aact} {cdir} {skill_id} {dash_ms} {cx} {cy} {lx} {ly} srv\n"
                );
                push_to_world_others_locked(&accounts, world, "", cworld, &cast_line);
                drop(accounts);
                if let Some(child) = d.melee_child_skill(&world.player_tables) {
                    let (aim_x, aim_y) =
                        compute_run_attack_ground_aim(cx, cy, lx, ly, tx, ty, cdir, run_speed);
                    let base_seed = now ^ ((skill_id as u64) << 12) ^ (lx as u64);
                    let delay = dash_frames + d.missle_generate_time(0, base_seed) as u64 + 2;
                    world.pending_melee.lock().expect("pending_melee").push(PendingMeleeStrike {
                        acct: name.clone(),
                        world_id: cworld,
                        child_skill_id: child.id,
                        skill_lv: lv,
                        target_npc_id: 0,
                        target_player: None,
                        aim_x,
                        aim_y,
                        fire_tick: now + delay,
                        seed: base_seed,
                    });
                }
                return out;
            }
            if let (Some((tx, ty)), Some(d)) = (ground_xy, sdef.filter(|d| !d.target_self && !d.is_aura && d.uses_server_missiles())) {
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.fight_state == 0 && !d.peace_can_use {
                    return "fail safe_zone\n".to_string();
                }
                let resolved = {
                    let root = world.root.lock().expect("root");
                    d.resolved_at_level(&root, lv)
                };
                if resolved.checks_cast_range(false) {
                    let max_range = {
                        let root = world.root.lock().expect("root");
                        world.player_tables.skill_range_at_level(&root, skill_id, lv) as f64 + 64.0
                    };
                    if scene_dist(tx, ty, role.x, role.y) > max_range {
                        return "fail too_far\n".to_string();
                    }
                }
                let now = world.frames.load(Ordering::Relaxed);
                if let Err(code) = role.check_skill_cadence(skill_id, now) {
                    return format!("fail {code}\n");
                }
                let prev_temps =
                    [28, 29, 30].map(|k| role.stats.task_temps.get(&k).copied().unwrap_or(0));
                let (cx, cy, cworld) = (role.x, role.y, role.world);
                let cdir = if tx != cx || ty != cy {
                    dir8_from_delta((tx - cx) as f32, (ty - cy) as f32 * 0.5)
                } else {
                    role.dir
                };
                role.dir = cdir;
                let cdur = role
                    .attack_interval_ms(&world.player_tables, skill_id, now)
                    .clamp(180, 1200) as u32;
                let seed = now ^ ((skill_id as u64) << 12) ^ (tx as u64);
                let base_dmg = damage_roll(role.stats.damage_min(), role.stats.damage_max(), seed ^ 0xA55A);
                let eval_dmg = {
                    let root = world.root.lock().expect("root");
                    role.stats.eval_skill_hit(
                        &root,
                        &world.player_tables,
                        Some(&resolved),
                        skill_id,
                        base_dmg,
                        lv,
                        seed ^ 0x5A5A,
                    )
                };
                if !role.try_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
                role.commit_skill_timers(&world.player_tables, skill_id, now);
                let attack_rating = role.stats.attack_rating_snapshot();
                let (worn, notices) =
                    role.stats.abrade_equipped(AbradeKind::Attack, seed ^ 0x4142_5241);
                if worn {
                    role.inv_dirty = true;
                    role.pending_msgs.extend(notices);
                }
                if role.stats.move_state == MoveState::Sit {
                    role.stats.move_state = MoveState::Stand;
                }
                role.last_combat_tick = now;
                role.stat_dirty = true;
                let mut out = String::new();
                flush_pending(role, &world.player_tables, &mut out);
                out.push_str(&format!(
                    "{}ok cast {skill_id}\n",
                    role.stats.stat_line(&world.player_tables)
                ));
                let caster_hash = crate::team::fnv1a(&name);
                let aact = action_kind_for_skill(&world.player_tables, skill_id);
                let cast_line = format!(
                    "pcast {caster_hash} {aact} {cdir} {skill_id} {cdur} {cx} {cy} {tx} {ty} srv\n"
                );
                let cast_delay = skill_release_delay_frames(
                    role.attack_interval_ms(&world.player_tables, skill_id, now),
                );
                push_to_world_others_locked(&accounts, world, "", cworld, &cast_line);
                drop(accounts);
                // No `add_skill_exp_with_root` on ground cast: EXP is only awarded on actual hit (60% roll).
                spawn_skill_missiles_delayed(
                    world,
                    &name,
                    cworld,
                    skill_id,
                    cx,
                    cy,
                    cx,
                    cy,
                    tx,
                    ty,
                    None,
                    lv,
                    &resolved,
                    attack_rating,
                    seed,
                    resolved.is_use_ar,
                    eval_dmg.phys_dmg,
                    eval_dmg.elem_dmg,
                    eval_dmg.elem,
                    &eval_dmg,
                    prev_temps,
                    0,
                    cast_delay,
                    now,
                );
                return out;
            }
            let is_aura = sdef_ref.is_aura;
            let resolved_ring = sdef
                .filter(|d| target_player_id.is_none() && !is_aura && d.target_enemy)
                .and_then(|d| {
                    let root = world.root.lock().expect("root");
                    let resolved = d.resolved_at_level(&root, lv);
                    (resolved.missles_form == 3).then_some(resolved)
                });
            if let Some(d) = resolved_ring.as_ref() {
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.fight_state == 0 && !d.peace_can_use {
                    return "fail safe_zone\n".to_string();
                }
                let now = world.frames.load(Ordering::Relaxed);
                if let Err(code) = role.check_skill_cadence(skill_id, now) {
                    return format!("fail {code}\n");
                }
                let prev_temps = [
                    role.stats.task_temps.get(&28).copied().unwrap_or(0),
                    role.stats.task_temps.get(&29).copied().unwrap_or(0),
                    role.stats.task_temps.get(&30).copied().unwrap_or(0),
                ];
                let (cx, cy, cworld, cdir) = (role.x, role.y, role.world, role.dir);
                let cdur = role
                    .attack_interval_ms(&world.player_tables, skill_id, now)
                    .clamp(180, 1200) as u32;
                let attack_rating = role.stats.attack_rating_snapshot();
                let seed = now ^ ((skill_id as u64) << 12) ^ (cx as u64);
                let base_dmg = damage_roll(role.stats.damage_min(), role.stats.damage_max(), seed ^ 0xA55A);
                let eval_dmg = {
                    let root = world.root.lock().expect("root");
                    role.stats.eval_skill_hit(
                        &root,
                        &world.player_tables,
                        sdef,
                        skill_id,
                        base_dmg,
                        lv,
                        seed ^ 0x5A5A,
                    )
                };
                let phys_base = eval_dmg.phys_dmg;
                let elem_base = eval_dmg.elem_dmg;
                let elem = eval_dmg.elem;
                let uses_ar = d.is_use_ar;

                if !role.try_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
                role.commit_skill_timers(&world.player_tables, skill_id, now);
                if role.stats.move_state == MoveState::Sit {
                    role.stats.move_state = MoveState::Stand;
                }
                role.last_combat_tick = now;
                role.stat_dirty = true;

                let resolved = d.clone();
                let mut out = String::new();
                flush_pending(role, &world.player_tables, &mut out);
                out.push_str(&format!(
                    "{}ok cast {skill_id}\n",
                    role.stats.stat_line(&world.player_tables)
                ));
                let caster_hash = crate::team::fnv1a(&name);
                let aact = action_kind_for_skill(&world.player_tables, skill_id);
                let srv = if resolved.uses_server_missiles() { " srv" } else { "" };
                let cast_line =
                    format!("pcast {caster_hash} {aact} {cdir} {skill_id} {cdur} {cx} {cy} {cx} {cy}{srv}\n");
                push_to_world_others_locked(&accounts, world, "", cworld, &cast_line);
                // Release `accounts` before spawning: `spawn_skill_missiles` locks it to push `mnew`.
                drop(accounts);
                spawn_ring_missiles(
                    world,
                    &name,
                    cworld,
                    skill_id,
                    cx,
                    cy,
                    lv,
                    &resolved,
                    attack_rating,
                    seed,
                    uses_ar,
                    phys_base,
                    elem_base,
                    elem,
                    &eval_dmg,
                    prev_temps,
                    now,
                );
                return out;
            }
            // Validate supported buff/heal/aura BEFORE deducting cost or committing timers (#306).
            enum SupportCastKind {
                Aura,
                Replenish269 { heal: (i32, i32, i32) },
                Replenish93 { heal: (i32, i32, i32), dmg_range: i32 },
                TimedBuff {
                    bonus: crate::player::AuraStateBonus,
                    frames: i32,
                    single_target: bool,
                    dmg_range: i32,
                },
            }
            let support_kind = if is_aura {
                SupportCastKind::Aura
            } else if skill_id == 269 {
                let heal = attribs.get("lifereplenish_v").copied().unwrap_or_default();
                if heal.0 <= 0 || heal.1 <= 0 {
                    return "fail unsupported_skill\n".to_string();
                }
                SupportCastKind::Replenish269 { heal }
            } else if skill_id == 93 {
                let heal = attribs.get("lifereplenish_v").copied().unwrap_or_default();
                if heal.0 <= 0 || heal.1 <= 0 {
                    return "fail unsupported_skill\n".to_string();
                }
                SupportCastKind::Replenish93 {
                    heal,
                    dmg_range: sdef_ref.missle_dmg_range.max(1),
                }
            } else if (sdef_ref.skill_style == 2 || sdef_ref.skill_style == 0)
                && sdef_ref.is_buff_or_heal()
                && !sdef_ref.is_passive()
                && !sdef_ref.lvl_set_script.is_empty()
            {
                let (bonus, frames) = crate::aura::extract_timed_bonus_from_ordered_attrs(&attribs_ordered);
                if frames <= 0 {
                    return "fail unsupported_skill\n".to_string();
                }
                // `KSkill::CastInitiativeSkill` (`0x08107a10`, `SkillStyle == 2`, e.g. 124/178)
                // applies only to ONE selected target (self or targeted ally), never AoE.
                // `KSkill::CastMissles` (`0x081039e0`, `SkillStyle == 0`, e.g. 15/171/173)
                // spawns a missile with `DmgRange` cells (`KMissle::ProcessCollision` `0x0808c950`).
                let single_target = sdef_ref.skill_style == 2 || !sdef_ref.target_ally;
                SupportCastKind::TimedBuff {
                    bonus,
                    frames,
                    single_target,
                    dmg_range: sdef_ref.missle_dmg_range.max(1),
                }
            } else {
                return "fail unsupported_skill\n".to_string();
            };

            // Resolve eligible target accounts in an immutable pass using `pk::relation` (`KNpcSet::GetRelation` `0x080b63d0`).
            let (now, pre_action_frames, pre_delay_frames, cdur, target_accts, aim_xy) = {
                let now = world.frames.load(Ordering::Relaxed);
                let Some(caster_ref) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                // Snapshot cast animation duration and frame cadence BEFORE applying the buff state,
                // matching `KNpc::DoOrdinSkill` (`0x0809c160`).
                let pre_action_frames = caster_ref.action_frames(&world.player_tables, skill_id, now).max(0) as u64;
                let pre_delay_frames = caster_ref.stats.skill_delay_frames(&world.player_tables, skill_id);
                let cdur = caster_ref
                    .attack_interval_ms(&world.player_tables, skill_id, now)
                    .clamp(220, 1200) as u32;
                let (cx, cy, cworld) = (caster_ref.x, caster_ref.y, caster_ref.world);
                let aim_xy = targeted_player.as_ref().map(|(_, tx, ty)| (*tx, *ty)).unwrap_or((cx, cy));
                let mut targets: Vec<String> = Vec::new();
                match &support_kind {
                    SupportCastKind::Aura | SupportCastKind::Replenish269 { .. } => {
                        targets.push(name.clone());
                    }
                    SupportCastKind::Replenish93 { dmg_range, .. } => {
                        let center = aim_xy;
                        if sdef_ref.target_self
                            && crate::combat::in_missile_damage_cells(center, (cx, cy), *dmg_range, false)
                        {
                            targets.push(name.clone());
                        }
                        for (acct_name, acct_state) in accounts.iter() {
                            if acct_name == &name {
                                continue;
                            }
                            let Some(ally) = acct_state.role.as_ref() else {
                                continue;
                            };
                            if ally.world != cworld || ally.stats.is_dead() {
                                continue;
                            }
                            if crate::pk::relation(caster_ref, ally, acct_name) != crate::pk::Relation::Ally {
                                continue;
                            }
                            if crate::combat::in_missile_damage_cells(center, (ally.x, ally.y), *dmg_range, false) {
                                targets.push(acct_name.clone());
                            }
                        }
                    }
                    SupportCastKind::TimedBuff { single_target, dmg_range, .. } => {
                        if *single_target {
                            let target_acct = targeted_player
                                .as_ref()
                                .map(|(a, _, _)| a.clone())
                                .unwrap_or_else(|| name.clone());
                            targets.push(target_acct);
                        } else {
                            // `SKILL_MF_AtTarget` (`6`: 171, 173) centers on targeted player if given;
                            // `SKILL_MF_Circle`/`AtFirer` (`3`: 15) always centers on caster.
                            let center = if sdef_ref.missles_form == 6 { aim_xy } else { (cx, cy) };
                            if sdef_ref.target_self
                                && crate::combat::in_missile_damage_cells(center, (cx, cy), *dmg_range, false)
                            {
                                targets.push(name.clone());
                            }
                            for (acct_name, acct_state) in accounts.iter() {
                                if acct_name == &name {
                                    continue;
                                }
                                let Some(ally) = acct_state.role.as_ref() else {
                                    continue;
                                };
                                if ally.world != cworld || ally.stats.is_dead() {
                                    continue;
                                }
                                if crate::pk::relation(caster_ref, ally, acct_name) != crate::pk::Relation::Ally {
                                    continue;
                                }
                                if crate::combat::in_missile_damage_cells(center, (ally.x, ally.y), *dmg_range, false) {
                                    targets.push(acct_name.clone());
                                }
                            }
                        }
                    }
                }
                (now, pre_action_frames, pre_delay_frames, cdur, targets, aim_xy)
            };

            // Pay cost, commit cadence timers, and update caster state.
            let (msg, cx, cy, cworld, cdir) = {
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if aim_xy.0 != role.x || aim_xy.1 != role.y {
                    role.dir = dir8_from_delta((aim_xy.0 - role.x) as f32, (aim_xy.1 - role.y) as f32 * 0.5);
                }
                let m = match &support_kind {
                    SupportCastKind::Aura => {
                        if role.active_aura.is_some_and(|(aid, _)| aid == skill_id) {
                            role.active_aura = Some((skill_id, lv));
                            "Vòng sáng hỗ trợ đang bật!".to_string()
                        } else {
                            if let Err(code) = role.check_skill_cadence(skill_id, now) {
                                return format!("fail {code}\n");
                            }
                            if !role.try_pay_skill_cost(cost_type, skill_cost) {
                                return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                            }
                            if !role.dev_flags.no_cd {
                                role.action_ready_frame = now.saturating_add(pre_action_frames);
                                if pre_delay_frames > 0 {
                                    role.skill_next_cast_frame
                                        .insert(skill_id, now.saturating_add(pre_delay_frames as u64));
                                } else {
                                    role.skill_next_cast_frame.remove(&skill_id);
                                }
                            }
                            if let Some((new_lv, true)) = role.stats.add_skill_exp(skill_id, 1, &world.player_tables) {
                                role.pending_msgs
                                    .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
                                role.stat_dirty = true;
                            }
                            role.active_aura = Some((skill_id, lv));
                            "Đã bật vòng sáng hỗ trợ!".to_string()
                        }
                    }
                    SupportCastKind::Replenish269 { heal } => {
                        if let Err(code) = role.check_skill_cadence(skill_id, now) {
                            return format!("fail {code}\n");
                        }
                        if !role.try_pay_skill_cost(cost_type, skill_cost) {
                            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                        }
                        if !role.dev_flags.no_cd {
                            role.action_ready_frame = now.saturating_add(pre_action_frames);
                            if pre_delay_frames > 0 {
                                role.skill_next_cast_frame
                                    .insert(skill_id, now.saturating_add(pre_delay_frames as u64));
                            } else {
                                role.skill_next_cast_frame.remove(&skill_id);
                            }
                        }
                        if role.stats.move_state == MoveState::Sit {
                            role.stats.move_state = MoveState::Stand;
                        }
                        if let Some((new_lv, true)) = role.stats.add_skill_exp(skill_id, 1, &world.player_tables) {
                            role.pending_msgs
                                .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
                            role.stat_dirty = true;
                        }
                        format!("Thi triển Băng Tâm Trái Ảnh, hồi phục {} Sinh lực mỗi nhịp!", heal.0)
                    }
                    SupportCastKind::Replenish93 { heal, .. } => {
                        if let Err(code) = role.check_skill_cadence(skill_id, now) {
                            return format!("fail {code}\n");
                        }
                        if !role.try_pay_skill_cost(cost_type, skill_cost) {
                            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                        }
                        if !role.dev_flags.no_cd {
                            role.action_ready_frame = now.saturating_add(pre_action_frames);
                            if pre_delay_frames > 0 {
                                role.skill_next_cast_frame
                                    .insert(skill_id, now.saturating_add(pre_delay_frames as u64));
                            } else {
                                role.skill_next_cast_frame.remove(&skill_id);
                            }
                        }
                        if role.stats.move_state == MoveState::Sit {
                            role.stats.move_state = MoveState::Stand;
                        }
                        if let Some((new_lv, true)) = role.stats.add_skill_exp(skill_id, 1, &world.player_tables) {
                            role.pending_msgs
                                .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
                            role.stat_dirty = true;
                        }
                        format!("Thi triển Từ Hàng Phổ Độ, hồi phục {} Sinh lực mỗi nhịp!", heal.0)
                    }
                    SupportCastKind::TimedBuff { .. } => {
                        if let Err(code) = role.check_skill_cadence(skill_id, now) {
                            return format!("fail {code}\n");
                        }
                        if !role.try_pay_skill_cost(cost_type, skill_cost) {
                            return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                        }
                        if !role.dev_flags.no_cd {
                            role.action_ready_frame = now.saturating_add(pre_action_frames);
                            if pre_delay_frames > 0 {
                                role.skill_next_cast_frame
                                    .insert(skill_id, now.saturating_add(pre_delay_frames as u64));
                            } else {
                                role.skill_next_cast_frame.remove(&skill_id);
                            }
                        }
                        if role.stats.move_state == MoveState::Sit {
                            role.stats.move_state = MoveState::Stand;
                        }
                        if let Some((new_lv, true)) = role.stats.add_skill_exp(skill_id, 1, &world.player_tables) {
                            role.pending_msgs
                                .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
                            role.stat_dirty = true;
                        }
                        "Kích hoạt võ công hỗ trợ thành công!".to_string()
                    }
                };
                (m, role.x, role.y, role.world, role.dir)
            };

            // Apply effect to every validated target (including self when eligible).
            match support_kind {
                SupportCastKind::Aura => {}
                SupportCastKind::Replenish269 { heal } | SupportCastKind::Replenish93 { heal, .. } => {
                    for acct_name in &target_accts {
                        if let Some(target) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) {
                            let cell = crate::replenish::cell_of(target.world, target.x, target.y);
                            target.stats.life_replenish.cast(skill_id, lv, sdef_ref, heal, now, cell);
                        }
                    }
                }
                SupportCastKind::TimedBuff { bonus, frames, .. } => {
                    let has_bonus = bonus != crate::player::AuraStateBonus::default();
                    for acct_name in &target_accts {
                        if let Some(target) = accounts.get_mut(acct_name).and_then(|a| a.role.as_mut()) {
                            if target.stats.apply_skill_state(skill_id, lv, frames) {
                                if has_bonus {
                                    target.stats.set_aura_bonus(skill_id, bonus);
                                    target.stats.recalc_equip_bonuses(&world.player_tables);
                                }
                                target.stat_dirty = true;
                            }
                        }
                    }
                }
            }

            let out = {
                let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                    return "fail enter first\n".to_string();
                };
                format!(
                    "msg {msg}\n{}ok cast {skill_id}\n",
                    role.stats.stat_line_with_curse(
                        &world.player_tables,
                        role.status.curse_walk_speed_p(world.frames.load(Ordering::Relaxed)),
                    )
                )
            };
            let caster_hash = crate::team::fnv1a(&name);
            let cast_line = format!(
                "pcast {caster_hash} magic {cdir} {skill_id} {cdur} {cx} {cy} {} {}\n",
                aim_xy.0, aim_xy.1
            );
            push_to_world_others_locked(&accounts, world, "", cworld, &cast_line);
            out
        }
        "aura" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let skill_id = parts.next().and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
            let now = world.frames.load(Ordering::Relaxed);
            let self_hash = crate::team::fnv1a(&name);
            let (reply, aworld, curse_line) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                // Aura stance selection/toggle only (not `KNpc::DoSkill`), so it does not call `KNpc::Cost`.
                if skill_id == 0 {
                    role.active_aura = None;
                    let ids = active_visual_state_ids(role, &world.player_tables, now);
                    ("ok aura 0\n".to_string(), role.world, format!("pcurse {self_hash} {}\n", format_curses_field(&ids)))
                } else if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                } else if role.stats.effective_skill_level(skill_id, &world.player_tables) < 1 {
                    return "fail skill_not_learned\n".to_string();
                } else {
                    let sdef = world.player_tables.skill_def(skill_id);
                    if !sdef.is_some_and(|d| d.is_aura) {
                        role.active_aura = None;
                        let ids = active_visual_state_ids(role, &world.player_tables, now);
                        ("ok aura 0\n".to_string(), role.world, format!("pcurse {self_hash} {}\n", format_curses_field(&ids)))
                    } else if !role.stats.check_skill_req_level(skill_id, &world.player_tables) {
                        return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
                    } else if role.stats.fight_state == 0 && sdef.is_some_and(|d| !d.peace_can_use) {
                        return "fail safe_zone\n".to_string();
                    } else if let Some(err) = sdef.and_then(|d| d.check_horse(role.stats.horse).err()) {
                        return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
                    } else if let Some(eqt_limit) = sdef.and_then(|d| d.check_weapon(role.stats.equipped_weapon_code()).err()) {
                        return format!(
                            "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
                            crate::player::weapon_limit_name(eqt_limit)
                        );
                    } else {
                        let lv = role.stats.effective_skill_level(skill_id, &world.player_tables);
                        role.active_aura = Some((skill_id, lv));
                        let role_world = role.world;
                        let ids = active_visual_state_ids(role, &world.player_tables, now);
                        let _ = role;
                        {
                            let root = world.root.lock().expect("root");
                            crate::aura::apply_aura_buff_now(
                                &root,
                                &world.player_tables,
                                &mut accounts,
                                &name,
                                skill_id,
                                lv,
                            );
                        }
                        let stat_line = accounts
                            .get(&name)
                            .and_then(|a| a.role.as_ref())
                            .map(|r| {
                                r.stats.stat_line_with_curse(
                                    &world.player_tables,
                                    r.status.curse_walk_speed_p(now),
                                )
                            })
                            .unwrap_or_default();
                        (
                            format!("ok aura {skill_id}\n{stat_line}"),
                            role_world,
                            format!("pcurse {self_hash} {}\n", format_curses_field(&ids)),
                        )
                    }
                }
            };
            push_to_world_others(world, &name, aworld, &curse_line);
            reply
        }
        "attack" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(npc_id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail attack <npc_id> [skill_id]\n".to_string();
            };
            let skill_id = parts.next().and_then(|v| v.parse::<u16>().ok()).unwrap_or(53);
            if skill_id == 210 {
                return "fail not_attack_skill\n".to_string();
            }
            if world.player_tables.is_trap_skill(skill_id) {
                return lay_trap(world, &name, skill_id);
            }
            let now = world.frames.load(Ordering::Relaxed);
            let is_npc = world
                .npcs
                .lock()
                .expect("npcs")
                .iter()
                .any(|n| n.id == npc_id);
            if !is_npc {
                return attack_player_target(world, &name, npc_id, skill_id, now);
            }

            enum CombatStep {
                Hit {
                    dmg: i32,
                    hp: i32,
                    hp_max: i32,
                    tokens: String,
                },
                Kill {
                    dmg: i32,
                    hp_max: i32,
                    tokens: String,
                    ev: NpcDeathEvent,
                },
                Miss,
            }

            let mut splash_deaths: Vec<NpcDeathEvent> = Vec::new();
            let mut pending_cast_push: Option<(i32, String)>;
            let step = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                if role.status.is_locked(now) {
                    return "fail stunned\n".to_string();
                }
                if role.stats.fight_state == 0 {
                    return "fail safe_zone\n".to_string();
                }
                let prev_temps = [
                    role.stats.task_temps.get(&28).copied().unwrap_or(0),
                    role.stats.task_temps.get(&29).copied().unwrap_or(0),
                    role.stats.task_temps.get(&30).copied().unwrap_or(0),
                ];
                let skill_lv = if CharacterStats::is_basic_attack(skill_id) {
                    1
                } else {
                    let lv = role.stats.effective_skill_level(skill_id, &world.player_tables);
                    if lv < 1 {
                        return "fail skill_not_learned\n".to_string();
                    }
                    if !role.stats.check_skill_req_level(skill_id, &world.player_tables) {
                        return "msg Đẳng cấp chưa đủ để thi triển kỹ năng này.\nfail req_level\n".to_string();
                    }
                    lv
                };
                let sdef = world.player_tables.skill_def(skill_id);
                if !CharacterStats::is_basic_attack(skill_id) {
                    if let Some(d) = sdef {
                        if d.skill_style == 3 {
                            return "msg Kỹ năng bị động chỉ hỗ trợ cộng điểm, không thể trực tiếp thi triển.\nfail passive_skill\n".to_string();
                        }
                        if d.is_aura {
                            return "msg Kỹ năng vòng sáng chỉ hỗ trợ, không thể dùng để tấn công trực tiếp.\nfail aura_skill\n".to_string();
                        }
                        if let Err(err) = d.check_horse(role.stats.horse) {
                            return format!("msg {}\nfail horse_limit\n", crate::player::horse_check_msg(err));
                        }
                        if let Err(eqt_limit) = d.check_weapon(role.stats.equipped_weapon_code()) {
                            return format!(
                                "msg Kỹ năng này yêu cầu vũ khí: {}! Hãy mở Hành trang [I] để đổi vũ khí.\nfail wrong_weapon\n",
                                crate::player::weapon_limit_name(eqt_limit)
                            );
                        }
                        let tgt = crate::player::SkillTarget::Entity {
                            is_player: false,
                            is_dialoger: false,
                            relation: crate::player::SkillRelation::Enemy,
                        };
                        if let Err(err) = d.check_target(tgt) {
                            return format!("fail {}\n", err.code());
                        }
                    }
                }
                let (cost_type, skill_cost) = if CharacterStats::is_basic_attack(skill_id) {
                    (0u8, 0i32)
                } else {
                    let Some(d) = sdef else {
                        return "fail unknown_skill\n".to_string();
                    };
                    let root = world.root.lock().expect("root");
                    d.skill_cost_at_level(&root, skill_lv)
                };
                if !role.can_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
                let max_range = {
        let root = world.root.lock().expect("root");
        world.player_tables.skill_range_at_level(&root, skill_id, skill_lv) as f64 + 64.0
    };
                let aoe_cells = if CharacterStats::is_basic_attack(skill_id) {
                    0
                } else {
                    sdef.map_or(0, |d| d.aoe_cells())
                };
                let seed = now ^ ((npc_id as u64) << 12) ^ (role.x as u64);
                let base_dmg = damage_roll(role.stats.damage_min(), role.stats.damage_max(), seed ^ 0xA55A);
                let eval_dmg = {
                    let root = world.root.lock().expect("root");
                    role.stats.eval_skill_hit(
                        &root,
                        &world.player_tables,
                        sdef,
                        skill_id,
                        base_dmg,
                        skill_lv,
                        seed ^ 0x5A5A,
                    )
                };
                let attack_rating = role.stats.attack_rating_snapshot();
                let player_ar = attack_rating.with_skill(eval_dmg.ar_pct);
                let phys_base = eval_dmg.phys_dmg;
                let elem_base = eval_dmg.elem_dmg;
                let elem = eval_dmg.elem;

                let mut npcs = world.npcs.lock().expect("npcs");
                let primary_idx = match npcs.iter().position(|n| n.id == npc_id && n.world == role.world) {
                    Some(idx) => idx,
                    None => {
                        drop(npcs);
                        return "fail no_npc\n".to_string();
                    }
                };
                if npcs[primary_idx].kind != 0 {
                    return "fail not_hostile\n".to_string();
                }
                if npcs[primary_idx].state.is_dead() {
                    return "fail dead\n".to_string();
                }
                let (tx, ty, tworld) = (npcs[primary_idx].x, npcs[primary_idx].y, npcs[primary_idx].world);
                let dist = scene_dist(tx, ty, role.x, role.y);
                if dist > max_range {
                    return "fail too_far\n".to_string();
                }
                if let Err(code) = role.check_skill_cadence(skill_id, now) {
                    return format!("fail {code}\n");
                }
                let (ax, ay) = (role.x, role.y);
                let adir = if tx != ax || ty != ay {
                    dir8_from_delta((tx - ax) as f32, (ty - ay) as f32 * 0.5)
                } else {
                    role.dir
                };
                role.dir = adir;
                let adur_ms = role
                    .attack_interval_ms(&world.player_tables, skill_id, now)
                    .clamp(180, 1200) as u32;
                let aact = action_kind_for_skill(&world.player_tables, skill_id);
                let caster_hash = crate::team::fnv1a(&name);
                let missile = sdef
                    .filter(|d| !CharacterStats::is_basic_attack(skill_id) && d.uses_server_missiles())
                    .map(|d| {
                        let root = world.root.lock().expect("root");
                        d.resolved_at_level(&root, skill_lv)
                    })
                    .filter(|d| d.uses_server_missiles());
                // `srv`: send the same decision to the client that the server uses to spawn missiles.
                // Also mark `SkillStyle == 1` melee skills whose child skill spawns server `mnew`
                // missiles (`322->326`, `323->327`, `324->407`, `325->408`, `40->224`, etc.) as `srv`
                // so the client does not spawn duplicate fake waves alongside authoritative `mnew` missiles.
                let melee_uses_srv = sdef.is_some_and(|d| {
                    !CharacterStats::is_basic_attack(skill_id)
                        && d.skill_style == 1
                        && d.melee_child_skill(&world.player_tables)
                            .is_some_and(|c| c.uses_server_missiles())
                });
                let srv = if missile.is_some() || melee_uses_srv { " srv" } else { "" };
                pending_cast_push = Some((
                    tworld,
                    format!("pcast {caster_hash} {aact} {adir} {skill_id} {adur_ms} {ax} {ay} {tx} {ty}{srv}\n"),
                ));

                if !role.try_pay_skill_cost(cost_type, skill_cost) {
                    return format!("fail {}\n", CharacterStats::skill_cost_fail_code(cost_type));
                }
                role.commit_skill_timers(&world.player_tables, skill_id, now);
                if role.stats.move_state == MoveState::Sit {
                    role.stats.move_state = MoveState::Stand;
                }
                role.last_combat_tick = now;

                // Target curse/debuff skills (bùa chú Ngũ Độc / Thiên Nhẫn / Côn Lôn):
                // Apply persistent timed debuffs in AOE around the target (both monsters and hostile players)
                // without direct damage or AR miss.
                if let Some(d) = sdef.filter(|d| d.is_curse()) {
                    let curse = {
                        let root = world.root.lock().expect("root");
                        d.evaluate_curse(&root, skill_id, skill_lv)
                    };
                    let curse_pushes = apply_curse_aoe(
                        world,
                        &mut accounts,
                        &mut npcs,
                        &name,
                        tworld,
                        tx,
                        ty,
                        skill_id,
                        skill_lv,
                        &curse,
                        aoe_cells,
                        Some(primary_idx),
                        None,
                        now,
                    );
                    drop(npcs);
                    let mut out = String::new();
                    if let Some(r) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                        r.stat_dirty = true;
                        flush_pending(r, &world.player_tables, &mut out);
                    }
                    out.push_str(&format!("ok attack {npc_id}\n"));
                    drop(accounts);
                    if let Some((pw, pline)) = pending_cast_push {
                        push_to_world_others(world, "", pw, &pline);
                    }
                    for (cw, cline) in curse_pushes {
                        push_to_world_others(world, "", cw, &cline);
                    }
                    return out;
                }

                // Mirrors `jx_linux_y`: only roll AttackRating when basic attack or `IsUseAR == 1`.
                let uses_ar = CharacterStats::is_basic_attack(skill_id)
                    || sdef.is_some_and(|d| d.is_use_ar);

                // `SkillStyle == 1` melee skills (`KNpc::CastMeleeSkill` `0x0809bfa0`):
                // `ChildSkillId` points to a child skill in `Skills.txt`. Deduct mana once and
                // schedule independent child-skill strikes at the parent skill's level.
                if let Some(d) = sdef.filter(|d| !CharacterStats::is_basic_attack(skill_id) && d.skill_style == 1) {
                    if let Some(child) = d.melee_child_skill(&world.player_tables) {
                        drop(npcs);
                        let abrade_seed = now ^ ((npc_id as u64) << 12) ^ (role.x as u64) ^ 0x4142_5241;
                        let (abraded, notices) = role.stats.abrade_equipped(AbradeKind::Attack, abrade_seed);
                        if abraded {
                            role.inv_dirty = true;
                            role.pending_msgs.extend(notices);
                        }
                        let mut strikes = Vec::new();
                        let base_seed = now ^ ((npc_id as u64) << 12) ^ ((skill_id as u64) << 4) ^ (ax as u64);
                        match d.missles_form {
                            // `DoManyAttack` (`0x0809bb10`) / `OnManyAttack` (`0x0809c680`).
                            12 => {
                                let count = d.child_skill_num.max(1) as usize;
                                let mut fire_tick = now;
                                for step in 0..count {
                                    let wait = d.melee_step_frames(step, base_seed ^ step as u64) as u64;
                                    fire_tick += wait;
                                    strikes.push(PendingMeleeStrike {
                                        acct: name.clone(),
                                        world_id: tworld,
                                        child_skill_id: child.id,
                                        skill_lv,
                                        target_npc_id: npc_id,
                                        target_player: None,
                                        aim_x: tx,
                                        aim_y: ty,
                                        fire_tick,
                                        seed: base_seed ^ ((step as u64).wrapping_mul(0x9E37_79B9)),
                                    });
                                }
                            }
                            // `DoBlurAttack` (`0x0809bed0`) / `OnSpecial1` (`0x0809cae0`): fires at 60% frame.
                            8 => {
                                let interval_ms = role.attack_interval_ms(&world.player_tables, skill_id, now);
                                let total = ((interval_ms * 18) / 1000).max(1);
                                let delay = ((total * 60 + 99) / 100).max(1) as u64;
                                strikes.push(PendingMeleeStrike {
                                    acct: name.clone(),
                                    world_id: tworld,
                                    child_skill_id: child.id,
                                    skill_lv,
                                    target_npc_id: npc_id,
                                    target_player: None,
                                    aim_x: tx,
                                    aim_y: ty,
                                    fire_tick: now + delay,
                                    seed: base_seed,
                                });
                            }
                            // `DoRunAttack` (`0x0809b9c0`) / `OnRunAttack` (`0x0809b880`) / `OnRun` (`0x0809b4d0`):
                            // Run toward the target obeying ground collision at `run_speed + skill_param1_v`,
                            // then wait `GetMissleGenerateTime(0) + 2` frames before firing the child skill.
                            11 => {
                                let (speed_bonus, run_range) = {
                                    let root = world.root.lock().expect("root");
                                    (
                                        d.run_attack_speed_bonus(&root, skill_lv),
                                        world.player_tables.skill_range_at_level(&root, skill_id, skill_lv) as f64,
                                    )
                                };
                                let run_speed = (world.player_tables.run_speed + speed_bonus).max(1);
                                let ((lx, ly), dash_frames) = compute_run_attack_pos(
                                    &world.obstacles,
                                    &world.traps,
                                    &world.toggle_gate_tids,
                                    tworld,
                                    ax,
                                    ay,
                                    tx,
                                    ty,
                                    run_range,
                                    run_speed,
                                );
                                if lx != ax || ly != ay {
                                    role.x = lx;
                                    role.y = ly;
                                    let dash_ms = ((dash_frames * 1000) / 18).clamp(160, 1200) as u32;
                                    pending_cast_push = Some((
                                        tworld,
                                        format!("pcast {caster_hash} {aact} {adir} {skill_id} {dash_ms} {ax} {ay} {lx} {ly} srv\n"),
                                    ));
                                    role.pending_events.push(format!("ok move {lx} {ly}"));
                                }
                                let delay = dash_frames + d.missle_generate_time(0, base_seed) as u64 + 2;
                                strikes.push(PendingMeleeStrike {
                                    acct: name.clone(),
                                    world_id: tworld,
                                    child_skill_id: child.id,
                                    skill_lv,
                                    target_npc_id: npc_id,
                                    target_player: None,
                                    aim_x: tx,
                                    aim_y: ty,
                                    fire_tick: now + delay,
                                    seed: base_seed,
                                });
                            }
                            _ => {
                                strikes.push(PendingMeleeStrike {
                                    acct: name.clone(),
                                    world_id: tworld,
                                    child_skill_id: child.id,
                                    skill_lv,
                                    target_npc_id: npc_id,
                                    target_player: None,
                                    aim_x: tx,
                                    aim_y: ty,
                                    fire_tick: now + 1,
                                    seed: base_seed,
                                });
                            }
                        }
                        role.stat_dirty = true;
                        let mut out = String::new();
                        flush_pending(role, &world.player_tables, &mut out);
                        out.push_str(&format!("ok attack {npc_id}\n"));
                        drop(accounts);
                        if let Some((pw, pline)) = pending_cast_push {
                            push_to_world_others(world, "", pw, &pline);
                        }
                        world.pending_melee.lock().expect("pending_melee").extend(strikes);
                        return out;
                    }
                }

                // Persistent areas and moving missiles share the server tick path.
                if let Some(resolved) = missile {
                    drop(npcs);
                    let abrade_seed = now ^ ((npc_id as u64) << 12) ^ (role.x as u64) ^ 0x4142_5241;
                    let (abraded, notices) = role.stats.abrade_equipped(AbradeKind::Attack, abrade_seed);
                    if abraded {
                        role.inv_dirty = true;
                        role.pending_msgs.extend(notices);
                    }
                    role.stat_dirty = true;
                    let mut out = String::new();
                    flush_pending(role, &world.player_tables, &mut out);
                    out.push_str(&format!("ok attack {npc_id}\n"));
                    let cast_delay = skill_release_delay_frames(
                        role.attack_interval_ms(&world.player_tables, skill_id, now),
                    );
                    drop(accounts);
                    if let Some((pw, pline)) = pending_cast_push {
                        push_to_world_others(world, "", pw, &pline);
                    }
                    if cast_delay > 0 {
                        world.pending_casts.lock().expect("pending_casts").push(
                            PendingSkillCast {
                                acct: name.clone(),
                                world_id: tworld,
                                skill_id,
                                skill_lv,
                                resolved,
                                target_npc_id: npc_id,
                                aim_x: tx,
                                aim_y: ty,
                                attack_rating,
                                seed,
                                uses_ar,
                                phys_base,
                                elem_base,
                                elem,
                                eval_dmg,
                                prev_temps,
                                fire_tick: now + cast_delay as u64,
                            },
                        );
                    } else {
                        spawn_skill_missiles(
                            world,
                            &name,
                            tworld,
                            skill_id,
                            ax,
                            ay,
                            ax,
                            ay,
                            tx,
                            ty,
                            Some(npc_id),
                            skill_lv,
                            &resolved,
                            attack_rating,
                            seed,
                            uses_ar,
                            phys_base,
                            elem_base,
                            elem,
                            &eval_dmg,
                            prev_temps,
                            0,
                            now,
                        );
                    }
                    return out;
                }

                let flight_frames = sdef
                    .map(|d| d.projectile_flight_frames(skill_id, dist))
                    .unwrap_or(0);
                if flight_frames > 0 {
                    drop(npcs);
                    let abrade_seed = now ^ ((npc_id as u64) << 12) ^ (role.x as u64) ^ 0x4142_5241;
                    let (abraded, notices) = role.stats.abrade_equipped(AbradeKind::Attack, abrade_seed);
                    if abraded {
                        role.inv_dirty = true;
                        role.pending_msgs.extend(notices);
                    }
                    role.stat_dirty = true;
                    let mut out = String::new();
                    flush_pending(role, &world.player_tables, &mut out);
                    out.push_str(&format!("ok attack {npc_id}\n"));
                    drop(accounts);
                    if let Some((pw, pline)) = pending_cast_push {
                        push_to_world_others(world, "", pw, &pline);
                    }
                    world.projectiles.lock().expect("projectiles").push(PendingProjectile {
                        acct: name,
                        world_id: tworld,
                        npc_id,
                        skill_lv,
                        impact_tick: now + flight_frames,
                        player_ar: attack_rating.with_skill(eval_dmg.ar_pct),
                        seed,
                        aoe_cells,
                        uses_ar,
                        phys_base,
                        elem_base,
                        elem,
                        eval_dmg,
                        prev_temps,
                    });
                    return out;
                }

                let atk_key = crate::combat::party_key_from(
                    &world.teams.lock().expect("teams").leader_map(),
                    &name,
                )
                .to_string();
                let mut primary_phys_lost = 0i32;
                let primary_step = {
                    let npc = &mut npcs[primary_idx];
                    let was_unaggroed = npc.aggro.is_none();
                    if crate::combat::attack_connects(
                        uses_ar,
                        player_ar,
                        (npc.def + npc.status.curse_def_add(now)).max(0),
                        eval_dmg.ignore_def,
                        seed,
                    ) {
                        let eff_phys = apply_curse_phys_dmg(
                            phys_base,
                            eval_dmg.phys_base_in,
                            eval_dmg.weapon_enh_pct,
                            &role.status,
                            now,
                        );
                        let mut eff_eval = eval_dmg.clone();
                        eff_eval.deadly_pct = (eff_eval.deadly_pct + role.status.curse_deadly_strike_p(now)).max(0);
                        let (hit_res, phys_lost) = compute_npc_hit_damage_split(
                            npc,
                            now,
                            &name,
                            skill_lv,
                            &role.stats,
                            &eff_eval,
                            eff_phys,
                            elem_base,
                            elem,
                            seed ^ 0xC817,
                        );
                        primary_phys_lost = phys_lost;
                        let dmg = if role.dev_flags.one_hit { npc.hp.max(1) } else { hit_res.dmg };
                        let tokens = hit_res.tokens();
                        if crate::player::roll_skill_exp_gain(seed ^ 0xC817) {
                            if let Some(dsdef) = sdef {
                                let leveled = {
                                    let root = world.root.lock().expect("root");
                                    let (exp_skill_id, gain) = dsdef.skill_exp_award_at_level(&root, skill_lv);
                                    role.stats.add_skill_exp_with_root(
                                        exp_skill_id,
                                        gain,
                                        &world.player_tables,
                                        &root,
                                    )
                                };
                                if let Some((new_lv, true)) = leveled {
                                    role.pending_msgs
                                        .push(format!("Chúc mừng! Kỹ năng đã tăng lên cấp {new_lv}!"));
                                    role.stat_dirty = true;
                                }
                            }
                        }
                        npc.record_damage(&atk_key, dmg);
                        npc.hp = (npc.hp - dmg).max(0);
                        if npc.hp <= 0 {
                            npc.state = NpcState::Dead {
                                death_tick: now,
                                revive_at: now + npc.revive_ticks,
                            };
                            npc.aggro = None;
                            let damage_records = npc.death_calc_exp.take_entries();
                            let kill_step = CombatStep::Kill {
                                dmg,
                                hp_max: npc.hp_max,
                                tokens,
                                ev: NpcDeathEvent {
                                    acct: name.clone(),
                                    npc_id: npc.id,
                                    exp: npc.exp,
                                    hp_max: npc.hp_max,
                                    npc_level: npc.level,
                                    npc_elite: npc.elite,
                                    npc_name: npc.name.clone(),
                                    npc_world: npc.world,
                                    npc_x: npc.x,
                                    npc_y: npc.y,
                                    has_drops: npc.has_drops,
                                    drop_rate_file: npc.drop_rate_file.clone(),
                                    treasure: npc.treasure,
                                    series: npc.series,
                                    script: npc.script.clone(),
                                    prev_temps,
                                    damage_records,
                                },
                            };
                            // Mirrors KNpc.cpp:1076 (`m_cGold.RecoverBackData()` on death)
                            npc.recover_gold_data();
                            kill_step
                        } else {
                            if !matches!(npc.state, NpcState::Attack { .. }) {
                                npc.try_do_hurt_with_chance(now, eval_dmg.do_hurt, now ^ ((npc.id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
                            }
                            if crate::combat::roll_knockback(eval_dmg.knockback_pct, seed ^ 0x4B42) {
                                let (nx, ny) = crate::combat::knockback_pos(
                                    npc.x,
                                    npc.y,
                                    ax,
                                    ay,
                                    64,
                                    npc.world,
                                    &world.obstacles,
                                );
                                npc.x = nx;
                                npc.y = ny;
                            }
                            if was_unaggroed {
                                npc.next_attack_tick = now + 8;
                            }
                            npc.aggro = Some(name.clone());
                            CombatStep::Hit {
                                dmg,
                                hp: npc.hp,
                                hp_max: npc.hp_max,
                                tokens,
                            }
                        }
                    } else {
                        if was_unaggroed {
                            npc.next_attack_tick = now + 8;
                        }
                        npc.aggro = Some(name.clone());
                        CombatStep::Miss
                    }
                };

                // AOE multi-target splash for area/multi-missile skills.
                // For radial ring skills (`MisslesForm == 3`), center the ring on the caster `(ax, ay)`
                // instead of the target `(tx, ty)`.
                if aoe_cells > 0 {
                    let is_ring = sdef.is_some_and(|d| d.missles_form == 3);
                    let (cx_aoe, cy_aoe) = if is_ring { (ax, ay) } else { (tx, ty) };
                    let max_splash = if is_ring { 16 } else { 6 };
                    let mut splash_count = 0usize;
                    let splash_phys = ((phys_base * 75) / 100).max(0);
                    let splash_elem = ((elem_base * 75) / 100).max(0);
                    for (idx, other) in npcs.iter_mut().enumerate() {
                        if idx == primary_idx
                            || other.world != tworld
                            || other.kind != 0
                            || other.state.is_dead()
                        {
                            continue;
                        }
                        if !crate::combat::in_missile_damage_cells((cx_aoe, cy_aoe), (other.x, other.y), aoe_cells, false) {
                            continue;
                        }
                        let splash_base_in = (eval_dmg.phys_base_in * 75) / 100;
                        let eff_s_phys = apply_curse_phys_dmg(
                            splash_phys,
                            splash_base_in,
                            eval_dmg.weapon_enh_pct,
                            &role.status,
                            now,
                        );
                        let mut eff_s_eval = eval_dmg.clone();
                        eff_s_eval.deadly_pct = (eff_s_eval.deadly_pct + role.status.curse_deadly_strike_p(now)).max(0);
                        let (hit_res, s_phys_lost) = compute_npc_hit_damage_split(
                            other,
                            now,
                            &name,
                            skill_lv,
                            &role.stats,
                            &eff_s_eval,
                            eff_s_phys,
                            splash_elem,
                            elem,
                            seed ^ 0xC817 ^ (other.id as u64),
                        );
                        let sdmg = if role.dev_flags.one_hit { other.hp.max(1) } else { hit_res.dmg };
                        let tokens = hit_res.tokens();
                        other.record_damage(&atk_key, sdmg);
                        other.hp = (other.hp - sdmg).max(0);
                        role.stats
                            .apply_steal(s_phys_lost, eval_dmg.steal_life, eval_dmg.steal_mana);
                        if other.hp <= 0 {
                            other.state = NpcState::Dead {
                                death_tick: now,
                                revive_at: now + other.revive_ticks,
                            };
                            other.aggro = None;
                            let hp_max = other.hp_max;
                            let damage_records = other.death_calc_exp.take_entries();
                            splash_deaths.push(NpcDeathEvent {
                                acct: name.clone(),
                                npc_id: other.id,
                                exp: other.exp,
                                hp_max,
                                npc_level: other.level,
                                npc_elite: other.elite,
                                npc_name: other.name.clone(),
                                npc_world: other.world,
                                npc_x: other.x,
                                npc_y: other.y,
                                has_drops: other.has_drops,
                                drop_rate_file: other.drop_rate_file.clone(),
                                treasure: other.treasure,
                                series: other.series,
                                script: other.script.clone(),
                                prev_temps,
                                damage_records,
                            });
                            other.recover_gold_data();
                            role.pending_events
                                .push(format!("hit {} {} 0 {} {tokens}", other.id, sdmg, hp_max));
                        } else {
                            if !matches!(other.state, NpcState::Attack { .. }) {
                                other.try_do_hurt_with_chance(now, eval_dmg.do_hurt, now ^ ((other.id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
                            }
                            if other.aggro.is_none() {
                                other.next_attack_tick = now + 10;
                            }
                            other.aggro = Some(name.clone());
                            role.pending_events.push(format!(
                                "hit {} {} {} {} {tokens}",
                                other.id, sdmg, other.hp, other.hp_max
                            ));
                        }
                        splash_count += 1;
                        if splash_count >= max_splash {
                            break;
                        }
                    }
                }
                match &primary_step {
                    CombatStep::Hit { .. } | CombatStep::Kill { .. } => {
                        role.stats
                            .apply_steal(primary_phys_lost, eval_dmg.steal_life, eval_dmg.steal_mana);
                    }
                    CombatStep::Miss => {}
                }
                primary_step
            };

            if let Some((pw, pline)) = pending_cast_push {
                push_to_world_others(world, "", pw, &pline);
            }

            for sev in &splash_deaths {
                finalize_background_npc_death(world, now, sev);
            }

            let (death_msgs, death_skills_changed) = if let CombatStep::Kill { ref ev, .. } = step {
                run_ondeath_script(world, ev)
            } else {
                (Vec::new(), false)
            };

            let was_kill = matches!(step, CombatStep::Kill { .. });
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let exp_res = match &step {
                    CombatStep::Kill { ev, .. } => distribute_npc_death_exp(world, &mut accounts, ev),
                    _ => DeathExpResult::default(),
                };
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let mut out = String::new();
                match step {
                    CombatStep::Miss => {
                        out.push_str(&format!("miss {npc_id}\n"));
                    }
                    CombatStep::Hit { dmg, hp, hp_max, tokens } => {
                        out.push_str(&format!("hit {npc_id} {dmg} {hp} {hp_max} {tokens}\n"));
                    }
                    CombatStep::Kill { dmg, hp_max, tokens, ev } => {
                        out.push_str(&format!("hit {npc_id} {dmg} 0 {hp_max} {tokens}\n"));
                        apply_npc_death_rewards(
                            world,
                            now,
                            role,
                            &ev,
                            &exp_res,
                            death_msgs,
                            death_skills_changed,
                            &mut out,
                        );
                    }
                }
                let abrade_seed = now ^ ((npc_id as u64) << 12) ^ (role.x as u64) ^ 0x4142_5241;
                let (abraded, notices) = role.stats.abrade_equipped(AbradeKind::Attack, abrade_seed);
                if abraded {
                    role.inv_dirty = true;
                    role.pending_msgs.extend(notices);
                }
                role.stat_dirty = true;
                flush_pending(role, &world.player_tables, &mut out);
                out.push_str(&format!("ok attack {npc_id}\n"));
                out
            };
            if was_kill {
                save_account_snapshot(world, &name);
            }
            out
        }
        // npcs [x y rx [ry]]: server-authoritative 3x3 region sync (512x1024 per region, KSubWorld/KRegion).
        // Client-supplied coordinates and radius are ignored to prevent map-hack snooping.
        "npcs" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            people_late_maps(world);
            let now = world.frames.load(Ordering::Relaxed);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            let mut out = String::new();
            flush_pending(role, &world.player_tables, &mut out);
            let role_world = role.world;
            let (cx, cy) = (role.x, role.y);
            let mut n = 0;
            {
                let npcs = world.npcs.lock().expect("npcs");
                for npc in npcs.iter() {
                    if npc.world == role_world
                        && npc.visible_at(now)
                        && in_sync_region(npc.x, npc.y, cx, cy)
                    {
                        let mut status_flags: u8 = 0;
                        if npc.status.poison_ticks > 0 {
                            status_flags |= 1;
                        }
                        if now < npc.status.slow_until {
                            status_flags |= 2;
                        }
                        if now < npc.status.stun_until {
                            status_flags |= 4;
                        }
                        let mut curse_ids = npc.active_curse_state_ids(now);
                        if now < npc.status.stun_until && !curse_ids.contains(&50) {
                            curse_ids.push(50);
                        }
                        let status_field = if curse_ids.is_empty() {
                            status_flags.to_string()
                        } else {
                            let list = curse_ids
                                .iter()
                                .map(|id| id.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            format!("{status_flags}:{list}")
                        };
                        out.push_str(&format!(
                            "npc {} {} {} {} {} {} {} {} {} {} {} s{} {}\n",
                            npc.id,
                            npc.x,
                            npc.y,
                            npc.template,
                            npc.cur_frame,
                            npc.kind,
                            npc.level,
                            npc.hp,
                            npc.hp_max,
                            npc.state.protocol_name(),
                            status_field,
                            npc.series.min(4),
                            npc.name.replace(' ', "_")
                        ));
                        n += 1;
                    }
                }
            }
            {
                let ground = world.ground_items.lock().expect("ground_items");
                for g in ground.iter() {
                    if g.world == role_world && in_sync_region(g.x, g.y, cx, cy) {
                        out.push_str(&g.protocol_line());
                    }
                }
            }
            out.push_str("drops_end\n");
            for obj in world.objs_of(role_world) {
                if in_sync_region(obj.x, obj.y, cx, cy) {
                    out.push_str(&format!(
                        "mapobj {} {} {} {} {} {}\n",
                        obj.id,
                        obj.x,
                        obj.y,
                        obj.data_id,
                        obj.dir,
                        obj.name.replace(' ', "_")
                    ));
                }
            }
            out.push_str("mapobjs_end\n");
            let teams = world.teams.lock().expect("teams");
            for (acct_name, acct) in accounts.iter() {
                if acct_name == &name {
                    continue;
                }
                let Some(other) = acct.role.as_ref() else {
                    continue;
                };
                if other.world != role_world
                    || other.stats.is_dead()
                    || !in_sync_region(other.x, other.y, cx, cy)
                {
                    continue;
                }
                let mut hash: u32 = 2166136261;
                for b in acct_name.as_bytes() {
                    hash ^= *b as u32;
                    hash = hash.wrapping_mul(16777619);
                }
                let mstate = if other.stats.is_dead() {
                    "dead"
                } else {
                    match other.stats.move_state {
                        MoveState::Run => "run",
                        MoveState::Walk => "walk",
                        MoveState::Sit => "sit",
                        MoveState::Stand => "stand",
                    }
                };
                let (hp_p, hp_lv) = other.stats.equipped[0]
                    .as_ref()
                    .map(|i| (i.particular as i32, i.level))
                    .unwrap_or((-1, 0));
                let (ar_p, ar_lv) = other.stats.equipped[3]
                    .as_ref()
                    .map(|i| (i.particular as i32, i.level))
                    .unwrap_or((-1, 0));
                let (wp_d, wp_p, wp_lv) = other.stats.equipped[2]
                    .as_ref()
                    .map(|i| (i.detail as i32, i.particular as i32, i.level))
                    .unwrap_or((-1, -1, 0));
                let hp_gold = other.stats.equipped[0].as_ref().map(|i| i.gold_id).unwrap_or(0);
                let ar_gold = other.stats.equipped[3].as_ref().map(|i| i.gold_id).unwrap_or(0);
                let wp_gold = other.stats.equipped[2].as_ref().map(|i| i.gold_id).unwrap_or(0);
                let eff_rs = other.stats.run_speed + if other.stats.horse { 6 } else { 0 };
                let has_gold = other
                    .stats
                    .equipped
                    .iter()
                    .flatten()
                    .any(|i| i.quality >= 2 && i.detail != 10);
                let camp = crate::pk::base_camp(&other.stats, &world.player_tables.factions);
                let curse_ids = active_visual_state_ids(other, &world.player_tables, now);
                let curses_field = format_curses_field(&curse_ids);
                let sflags = role_status_flags(other, now);
                out.push_str(&format!(
                    "player {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}\n",
                    hash,
                    other.x,
                    other.y,
                    other.stats.life,
                    other.stats.life_max,
                    other.stats.level,
                    if other.stats.horse { 1 } else { 0 },
                    mstate,
                    eff_rs,
                    hp_p,
                    hp_lv,
                    ar_p,
                    ar_lv,
                    wp_d,
                    wp_p,
                    wp_lv,
                    other.name.replace(' ', "_"),
                    other.stats.sex,
                    if has_gold { 1 } else { 0 },
                    camp,
                    curses_field,
                    other.dir,
                    other.stats.pk_mode,
                    sflags,
                    hp_gold,
                    ar_gold,
                    wp_gold
                ));
                let eff_menu_state = if other.menu_state != 0 {
                    other.menu_state
                } else if teams.is_leader_open(acct_name) {
                    crate::menu_state::MENU_STATE_TEAM_OPEN
                } else {
                    crate::menu_state::MENU_STATE_NORMAL
                };
                if eff_menu_state != crate::menu_state::MENU_STATE_NORMAL {
                    out.push_str(&crate::menu_state::format_menu_state_line(
                        hash,
                        eff_menu_state,
                        &other.trade_banner,
                    ));
                    out.push('\n');
                }
            }
            drop(teams);
            out.push_str("players_end\n");
            out.push_str(&format!("ok npcs {n}\n"));
            out
        }
        "inv" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                return "fail enter first\n".to_string();
            };
            format!("{}ok inv\n", role.stats.inv_lines())
        }
        "team_create" | "team_invite" | "team_reply" | "team_open" | "team_close" | "team_apply" | "team_reply_apply" | "team_leave" | "team_dismiss" | "team_kick" | "team_captain"
        | "team_nearby" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            crate::team::command(world, &name, verb, &mut parts)
        }
        "pickup" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể nhặt vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(drop_id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail pickup <drop_id>\n".to_string();
            };
            enum PickupStep {
                Done(String),
                RunScript {
                    picked_meta: (u32, i32, i32, i32, u64, Option<String>, u64, u64),
                    item: crate::item::ItemInstance,
                    script: String,
                },
            }
            let now = world.frames.load(Ordering::Relaxed);
            let step = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let picker_team = accounts
                    .get(&name)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| r.team_id)
                    .unwrap_or(0);
                let (picker_world, picker_x, picker_y, picker_dead) = {
                    let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                        return "fail enter first\n".to_string();
                    };
                    (role.world, role.x, role.y, role.stats.is_dead())
                };
                if picker_dead {
                    return "fail player_dead\n".to_string();
                }
                let mut ground = world.ground_items.lock().expect("ground_items");
                let Some(pos) = ground.iter().position(|g| g.id == drop_id && g.world == picker_world) else {
                    return "fail no_drop\n".to_string();
                };
                // Verified against `jx_linux_y::KPlayer::ServerPickUpItem` (`0x080d1110`):
                // max pickup distance squared is 40000 (radius 200).
                let dx = (ground[pos].x - picker_x) as i64;
                let dy = (ground[pos].y - picker_y) as i64;
                if dx * dx + dy * dy > 40_000 {
                    return "fail too_far\n".to_string();
                }
                // Ownership protection window (`OBJ_BELONG_TIME = 600` frames):
                // only owner (and teammates, except for quest items) may pick up.
                if let Some(owner) = ground[pos].owner.as_deref() {
                    if now < ground[pos].belong_until && owner != name {
                        let is_quest = matches!(
                            &ground[pos].kind,
                            GroundKind::Item(it) if it.genre == crate::item::ITEM_GENRE_QUEST
                        );
                        let same_team = !is_quest
                            && picker_team > 0
                            && accounts
                                .get(owner)
                                .and_then(|a| a.role.as_ref())
                                .is_some_and(|r| r.team_id == picker_team);
                        if !same_team {
                            return "msg Vật phẩm này đang được bảo vệ cho chủ sở hữu!\nfail not_owner\n".to_string();
                        }
                    }
                }
                let role = accounts.get_mut(&name).and_then(|a| a.role.as_mut()).unwrap();
                let picked = ground.remove(pos);
                let mut out = String::new();
                match picked.kind {
                    GroundKind::Money(amt) => {
                        let Some(next_cash) = crate::item::checked_add_cash(role.stats.cash, amt) else {
                            ground.insert(pos, picked);
                            return "msg Ngân lượng mang theo đã đầy!\nfail cash_overflow\n".to_string();
                        };
                        role.stats.cash = next_cash;
                        out.push_str(&format!("chat_sys Nhặt được {amt} lượng bạc!\n"));
                        out.push_str(&role.stats.stat_line(&world.player_tables));
                        role.stat_dirty = false;
                        push_quest_lines_and_hash(world, role, &mut out);
                        out.push_str(&format!("ok pickup {drop_id}\n"));
                        PickupStep::Done(out)
                    }
                    GroundKind::Item(item) => {
                        if let Some(script_vpath) = world
                            .item_catalog
                            .item_script(item.genre, item.detail, item.particular)
                            .or_else(|| jx_item::virtual_map_scroll_script(item.genre, item.detail, item.particular))
                        {
                            PickupStep::RunScript {
                                picked_meta: (
                                    picked.id,
                                    picked.world,
                                    picked.x,
                                    picked.y,
                                    picked.spawned_tick,
                                    picked.owner,
                                    picked.belong_until,
                                    picked.life_ticks,
                                ),
                                item,
                                script: script_vpath.to_string(),
                            }
                        } else {
                            let iname = item.name.clone();
                            match role.stats.add_to_bag(item) {
                                Ok(_) => {
                                    out.push_str(&format!("chat_sys Nhặt được trang bị [{iname}]!\n"));
                                    out.push_str(&role.stats.inv_lines());
                                    push_quest_lines_and_hash(world, role, &mut out);
                                    out.push_str(&format!("ok pickup {drop_id}\n"));
                                    PickupStep::Done(out)
                                }
                                Err(item) => {
                                    ground.insert(
                                        pos,
                                        GroundItem {
                                            id: picked.id,
                                            world: picked.world,
                                            x: picked.x,
                                            y: picked.y,
                                            spawned_tick: picked.spawned_tick,
                                            owner: picked.owner,
                                            belong_until: picked.belong_until,
                                            life_ticks: picked.life_ticks,
                                            kind: GroundKind::Item(item),
                                        },
                                    );
                                    return "msg Hành trang không đủ chỗ trống!\nfail bag_full\n".to_string();
                                }
                            }
                        }
                    }
                }
            };
            let out = match step {
                PickupStep::Done(out) => out,
                PickupStep::RunScript {
                    picked_meta: (gid, gworld, gx, gy, gtick, gowner, gbelong, glife),
                    item,
                    script,
                } => {
                    let is_virtual = jx_item::is_virtual_map_scroll(item.genre, item.detail, item.particular);
                    let script_res = run_role_script_arg(world, &name, &script, "PickUp", item.uid as i64);
                    let mut out = String::new();
                    let (consumed, updated_stats, pickup_others, script_failed) = match script_res {
                        Ok((outcome, snap)) => {
                            for m in &outcome.messages {
                                out.push_str(&format!("msg {}\n", clean_line(m)));
                            }
                            (outcome.return_int == Some(0) || is_virtual, Some(snap.stats), snap.others, false)
                        }
                        Err(err) => {
                            if is_virtual {
                                eprintln!("[pickup] virtual map scroll {} script error: {err}", item.particular);
                            }
                            (is_virtual, None, Vec::new(), true)
                        }
                    };
                    let (out, other_deliveries) = {
                        let mut accounts = world.accounts.lock().expect("accounts");
                        let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                            return "fail enter first\n".to_string();
                        };
                        if let Some(new_stats) = updated_stats {
                            role.stats = new_stats;
                        }
                        if is_virtual && script_failed {
                            apply_virtual_map_scroll(role, item.particular, &mut out);
                        }
                        if consumed {
                            out.push_str(&format!("chat_sys Bạn nhận được một cái {}\n", item.name));
                            out.push_str(&role.stats.stat_line(&world.player_tables));
                            role.stat_dirty = false;
                            push_quest_lines_and_hash(world, role, &mut out);
                        } else {
                            let iname = item.name.clone();
                            match role.stats.add_to_bag(item) {
                                Ok(_) => {
                                    out.push_str(&format!("chat_sys Bạn nhận được một cái {iname}\n"));
                                    out.push_str(&role.stats.inv_lines());
                                    push_quest_lines_and_hash(world, role, &mut out);
                                }
                                Err(item) => {
                                    let mut ground = world.ground_items.lock().expect("ground_items");
                                    ground.push(GroundItem {
                                        id: gid,
                                        world: gworld,
                                        x: gx,
                                        y: gy,
                                        spawned_tick: gtick,
                                        owner: gowner,
                                        belong_until: gbelong,
                                        life_ticks: glife,
                                        kind: GroundKind::Item(item),
                                    });
                                    return "msg Hành trang không đủ chỗ trống!\nfail bag_full\n".to_string();
                                }
                            }
                        }
                        out.push_str(&format!("ok pickup {drop_id}\n"));
                        let deliveries = apply_other_script_players_locked(
                            world,
                            &mut accounts,
                            &script,
                            pickup_others,
                        );
                        (out, deliveries)
                    };
                    deliver_other_script_players(world, other_deliveries);
                    out
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "equip" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail equip <uid> [slot]\n".to_string();
            };
            let target_slot = parts.next().and_then(|v| v.parse::<usize>().ok());
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                match role.stats.equip_from_bag_slot(uid, target_slot, &world.player_tables) {
                    Ok(iname) => {
                        role.stat_dirty = false;
                        format!(
                            "msg Đã trang bị [{iname}]!\n{}{}ok equip {uid}\n",
                            role.stats.stat_line(&world.player_tables),
                            role.stats.inv_lines()
                        )
                    }
                    Err(reason) => return format!("fail {reason}\n"),
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "unequip" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(slot) = parts.next().and_then(|v| v.parse::<usize>().ok()) else {
                return "fail unequip <slot> [tab gx gy]\n".to_string();
            };
            let target = match parts.map(str::parse::<u8>).collect::<Result<Vec<_>, _>>().as_deref() {
                Ok([]) => None,
                Ok(&[tab, gx, gy]) => Some((tab, gx, gy)),
                _ => return "fail unequip <slot> [tab gx gy]\n".to_string(),
            };
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                match role.stats.unequip_slot_to(slot, target, &world.player_tables) {
                    Ok(iname) => {
                        role.stat_dirty = false;
                        format!(
                            "msg Đã tháo [{iname}] về hành trang!\n{}{}ok unequip {slot}\n",
                            role.stats.stat_line(&world.player_tables),
                            role.stats.inv_lines()
                        )
                    }
                    Err("bag_no_space") => return "msg Vị trí trong Hành trang đã bị chiếm hoặc không đủ ô!\nfail bag_no_space\n".to_string(),
                    Err(reason) => return format!("fail {reason}\n"),
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "dropitem" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể vứt vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail dropitem <uid>\n".to_string();
            };
            let now = world.frames.load(Ordering::Relaxed);
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                if role
                    .stats
                    .bag
                    .iter()
                    .find(|i| i.uid == uid)
                    .is_some_and(|item| world.modules.is_bound(item))
                {
                    return "msg Vật phẩm cố định không thể vứt bỏ!\nfail bound_item\n".to_string();
                }
                let Some(item) = role.stats.remove_from_bag(uid) else {
                    return "fail no_item\n".to_string();
                };
                let iname = item.name.clone();
                let drop_id = world.next_uid.fetch_add(1, Ordering::Relaxed);
                {
                    let mut ground = world.ground_items.lock().expect("ground_items");
                    ground.push(GroundItem {
                        id: drop_id,
                        world: role.world,
                        x: role.x,
                        y: role.y,
                        spawned_tick: now,
                        owner: None,
                        belong_until: 0,
                        life_ticks: world.item_catalog.obj_lifetime(item.obj_idx),
                        kind: GroundKind::Item(item),
                    });
                }
                format!("msg Đã vứt bỏ [{iname}]!\n{}ok dropitem {uid}\n", role.stats.inv_lines())
            };
            save_account_snapshot(world, &name);
            reply
        }
        // revive: "Về thành dưỡng sức" (KPlayer::Revive(REMOTE_REVIVE_TYPE))
        "revive" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.stats.is_dead() {
                    return "fail not_dead\n".to_string();
                }
                let (rw, rx, ry) = match role.stats.death_rev_pos {
                    Some(d) => match d.mps {
                        Some((x, y)) => (d.world, x, y),
                        None => world.resolve_revive_pos(d.world, d.rev_id, role.world),
                    },
                    None => world.resolve_revive_pos(role.stats.rev_pos.0, role.stats.rev_pos.1, role.world),
                };
                role.world = rw;
                role.x = rx;
                role.y = ry;
                role.last_trap_id = 0;
                role.dialog = None;
                role.open_box_at = None;
                role.open_shop_at = None;
                role.open_shop_id = 0;
                role.open_ktc = false;
                role.stats.set_fight_state(0);
                role.stats.move_state = MoveState::Stand;
                role.stats.clear_potion_states();
                role.stats.life = role.stats.life_max;
                role.stats.mana = role.stats.mana_max;
                role.stats.stamina = role.stats.stamina_max;
                role.stat_dirty = false;
                {
                    let mut npcs = world.npcs.lock().expect("npcs");
                    for npc in npcs.iter_mut() {
                        if npc.aggro.as_deref() == Some(name.as_str()) {
                            npc.aggro = None;
                        }
                    }
                }
                let mut out = String::new();
                out.push_str(&role.stats.stat_line(&world.player_tables));
                out.push_str(&format!("warp {rw} {rx} {ry}\n"));
                push_quest_lines_and_hash(world, role, &mut out);
                out.push_str("msg Bạn đã về thành dưỡng sức!\n");
                out.push_str(&format!("ok revive {rw} {rx} {ry}\n"));
                out
            };
            save_account_snapshot(world, &name);
            out
        }
        "horse" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.stats.horse {
                    if role.stats.equipped[10].is_none() {
                        return "msg Bạn không có ngựa!\nfail no_horse\n".to_string();
                    }
                    role.stats.horse = true;
                } else {
                    role.stats.horse = false;
                }
                role.stats.recalc_equip_bonuses(&world.player_tables);
                let on = if role.stats.horse { 1 } else { 0 };
                let msg = if role.stats.horse {
                    "Đã lên ngựa! Tốc độ di chuyển tăng mạnh."
                } else {
                    "Đã xuống ngựa."
                };
                format!(
                    "msg {msg}\n{}{}ok horse {on}\n",
                    role.stats.stat_line(&world.player_tables),
                    role.stats.skill_bonus_line()
                )
            };
            save_account_snapshot(world, &name);
            out
        }
        // Direct free warp disabled (task `asdi`); teleport via Lua `NewWorld` (Thần Hành Phù / Xa Phu).
        "warp" => "msg Hãy dùng Thần Hành Phù hoặc Xa Phu để di chuyển giữa các bản đồ!\nfail warp_disabled\n".to_string(),
        // StoreBox (Rương Chứa Đồ 6×10 = 60 ô + gửi/rút tiền) — bắt buộc gặp NPC/Rương trong thành
        "box_open" => {
            "msg Hãy đến gặp Rương Chứa Đồ trong thành để mở rương!\nfail need_npc\n".to_string()
        }
        "box_close" => {
            if let Some(name) = account.clone() {
                let mut accounts = world.accounts.lock().expect("accounts");
                if let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    role.open_box_at = None;
                }
            }
            "ok box_close\n".to_string()
        }
        "shop_close" => {
            if let Some(name) = account.clone() {
                let mut accounts = world.accounts.lock().expect("accounts");
                if let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                    role.open_ktc = false;
                }
            }
            "ok shop_close\n".to_string()
        }
        "dialog_close" => {
            if let Some(name) = account.clone() {
                let mut accounts = world.accounts.lock().expect("accounts");
                if let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    role.dialog = None;
                }
            }
            "ok dialog_close\n".to_string()
        }
        // Kỳ Trân Các: giữ nút mở nhanh nhưng chỉ cho mở trong khu vực phi chiến đấu (fight_state == 0)
        "ktc_open" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            if role.stats.fight_state != 0 {
                role.open_ktc = false;
                return "msg Chỉ có thể mở Kỳ Trân Các trong khu vực không chiến đấu (phi chiến đấu)!\nfail combat_zone\n".to_string();
            }
            role.open_ktc = true;
            "shop_open 0\nok ktc_open\n".to_string()
        }
        "bag_move" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail bag_move <uid> [tab] <gx> <gy>\n".to_string();
            };
            let p1 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p2 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p3 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let (tab, gx, gy) = match (p1, p2, p3) {
                (Some(t), Some(x), Some(y)) => (t, x, y),
                (Some(x), Some(y), None) => (0, x, y),
                _ => return "fail bag_move <uid> [tab] <gx> <gy>\n".to_string(),
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                match role.stats.move_in_bag(uid, tab, gx, gy) {
                    Ok(other) => format!("{}ok bag_move {uid}{}\n", role.stats.inv_lines(), exchanged(other)),
                    Err("no_space") => return "msg Không thể đặt vật phẩm vào vị trí này!\nfail no_space\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_put" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể cất vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail box_put <uid> [[tab] gx gy]\n".to_string();
            };
            let p1 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p2 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p3 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let target = match (p1, p2, p3) {
                (Some(t), Some(x), Some(y)) => Some((t, x, y)),
                (Some(x), Some(y), None) => Some((0, x, y)),
                _ => None,
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành để cất vật phẩm!\nfail need_npc\n".to_string();
                }
                match role.stats.put_in_store_box(uid, target) {
                    Ok((iname, other)) => {
                        let mut out = format!("msg Đã cất [{iname}] vào Rương chứa đồ.\n");
                        out.push_str(&role.stats.inv_lines());
                        out.push_str(&role.stats.stat_line(&world.player_tables));
                        emit_store_box_lines(role, &mut out);
                        out.push_str(&format!("ok box_put {uid}{}\n", exchanged(other)));
                        out
                    }
                    Err("box_full") => return "msg Rương chứa đồ không đủ chỗ trống!\nfail box_full\n".to_string(),
                    Err("box_no_space") => return "msg Vị trí trong Rương đã bị chiếm hoặc không đủ ô!\nfail box_no_space\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_take" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể lấy vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail box_take <uid> [[tab] gx gy]\n".to_string();
            };
            let p1 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p2 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p3 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let target = match (p1, p2, p3) {
                (Some(t), Some(x), Some(y)) => Some((t, x, y)),
                (Some(x), Some(y), None) => Some((0, x, y)),
                _ => None,
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành để lấy vật phẩm!\nfail need_npc\n".to_string();
                }
                match role.stats.take_from_store_box(uid, target) {
                    Ok((iname, other)) => {
                        let mut out = format!("msg Đã lấy [{iname}] về Hành trang.\n");
                        out.push_str(&role.stats.inv_lines());
                        out.push_str(&role.stats.stat_line(&world.player_tables));
                        emit_store_box_lines(role, &mut out);
                        out.push_str(&format!("ok box_take {uid}{}\n", exchanged(other)));
                        out
                    }
                    Err("bag_full") => return "msg Hành trang không đủ chỗ trống!\nfail bag_full\n".to_string(),
                    Err("bag_no_space") => return "msg Vị trí trong Hành trang đã bị chiếm hoặc không đủ ô!\nfail bag_no_space\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_move" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể di chuyển vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail box_move <uid> [tab] <gx> <gy>\n".to_string();
            };
            let p1 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p2 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let p3 = parts.next().and_then(|v| v.parse::<u8>().ok());
            let (tab, gx, gy) = match (p1, p2, p3) {
                (Some(t), Some(x), Some(y)) => (t, x, y),
                (Some(x), Some(y), None) => (0, x, y),
                _ => return "fail box_move <uid> [tab] <gx> <gy>\n".to_string(),
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành!\nfail need_npc\n".to_string();
                }
                match role.stats.move_in_store_box(uid, tab, gx, gy) {
                    Ok(other) => {
                        let mut out = String::new();
                        emit_store_box_lines(role, &mut out);
                        out.push_str(&format!("ok box_move {uid}{}\n", exchanged(other)));
                        out
                    }
                    Err("box_no_space") => return "msg Vị trí trong Rương đã bị chiếm hoặc không đủ ô!\nfail box_no_space\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "bag_split" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail bag_split <uid> <qty>\n".to_string();
            };
            let Some(qty) = parts.next().and_then(|v| v.parse::<u16>().ok()) else {
                return "fail bag_split <uid> <qty>\n".to_string();
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                match role.stats.split_in_bag(uid, qty, &mut || world.next_uid.fetch_add(1, Ordering::Relaxed)) {
                    Ok(new_uid) => format!(
                        "{}{}ok bag_split {new_uid}\n",
                        role.stats.inv_lines(),
                        role.stats.stat_line(&world.player_tables)
                    ),
                    Err("bag_full") => return "msg Hành trang không đủ chỗ trống để tách vật phẩm!\nfail bag_full\n".to_string(),
                    Err("not_stackable") => return "msg Vật phẩm này không thể tách!\nfail not_stackable\n".to_string(),
                    Err("bad_qty") => return "msg Số lượng tách không hợp lệ!\nfail bad_qty\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_split" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể tách vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail box_split <uid> <qty>\n".to_string();
            };
            let Some(qty) = parts.next().and_then(|v| v.parse::<u16>().ok()) else {
                return "fail box_split <uid> <qty>\n".to_string();
            };
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành!\nfail need_npc\n".to_string();
                }
                match role.stats.split_in_store_box(uid, qty, &mut || world.next_uid.fetch_add(1, Ordering::Relaxed)) {
                    Ok(new_uid) => {
                        let mut out = String::new();
                        emit_store_box_lines(role, &mut out);
                        out.push_str(&format!("ok box_split {new_uid}\n"));
                        out
                    }
                    Err("box_full") => return "msg Rương chứa đồ không đủ chỗ trống để tách vật phẩm!\nfail box_full\n".to_string(),
                    Err("not_stackable") => return "msg Vật phẩm này không thể tách!\nfail not_stackable\n".to_string(),
                    Err("bad_qty") => return "msg Số lượng tách không hợp lệ!\nfail bad_qty\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_equip" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể trang bị từ Rương khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail box_equip <uid> [slot]\n".to_string();
            };
            let target_slot = parts.next().and_then(|v| v.parse::<usize>().ok());
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành!\nfail need_npc\n".to_string();
                }
                match role.stats.equip_from_store_box(uid, target_slot, &world.player_tables) {
                    Ok(iname) => {
                        role.stat_dirty = false;
                        let mut out = format!("msg Đã trang bị [{iname}] từ Rương!\n");
                        out.push_str(&role.stats.stat_line(&world.player_tables));
                        out.push_str(&role.stats.inv_lines());
                        emit_store_box_lines(role, &mut out);
                        out.push_str(&format!("ok box_equip {uid}\n"));
                        out
                    }
                    Err("box_full") => return "msg Rương chứa đồ không đủ chỗ trống để đổi trang bị!\nfail box_full\n".to_string(),
                    Err(e) => return format!("fail {e}\n"),
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_deposit" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(req) = parts.next().and_then(|v| v.parse::<i32>().ok()) else {
                return "fail box_deposit <amount>\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể gửi tiền khi đang giao dịch!\nfail trading\n".to_string();
            }
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.fight_state != 0 {
                    return "msg Không thể gửi tiền khi đang trong trạng thái chiến đấu!\nfail fight_mode\n".to_string();
                }
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành!\nfail need_npc\n".to_string();
                }
                let amt = req.max(0).min(role.stats.cash);
                if amt <= 0 {
                    return "msg Không đủ ngân lượng để gửi vào Rương.\nfail no_cash\n".to_string();
                }
                let Some(next_store) = crate::item::checked_add_cash(role.stats.store_cash, amt) else {
                    return "msg Ngân lượng trong Rương đã đầy!\nfail cash_overflow\n".to_string();
                };
                role.stats.cash -= amt;
                role.stats.store_cash = next_store;
                let mut out = format!("msg Đã gửi {amt} lượng vào Rương chứa đồ.\n");
                out.push_str(&role.stats.stat_line(&world.player_tables));
                emit_store_box_lines(role, &mut out);
                out.push_str(&format!("ok box_deposit {amt}\n"));
                out
            };
            save_account_snapshot(world, &name);
            out
        }
        "box_withdraw" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(req) = parts.next().and_then(|v| v.parse::<i32>().ok()) else {
                return "fail box_withdraw <amount>\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể rút tiền khi đang giao dịch!\nfail trading\n".to_string();
            }
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.fight_state != 0 {
                    return "msg Không thể rút tiền khi đang trong trạng thái chiến đấu!\nfail fight_mode\n".to_string();
                }
                if !role.is_near_open_box() {
                    role.open_box_at = None;
                    return "msg Hãy đến gặp Rương Chứa Đồ trong thành!\nfail need_npc\n".to_string();
                }
                let amt = req.max(0).min(role.stats.store_cash);
                if amt <= 0 {
                    return "msg Không đủ ngân lượng trong Rương để rút.\nfail no_cash\n".to_string();
                }
                let Some(next_cash) = crate::item::checked_add_cash(role.stats.cash, amt) else {
                    return "msg Ngân lượng mang theo đã đầy!\nfail cash_overflow\n".to_string();
                };
                role.stats.store_cash -= amt;
                role.stats.cash = next_cash;
                let mut out = format!("msg Đã rút {amt} lượng từ Rương chứa đồ.\n");
                out.push_str(&role.stats.stat_line(&world.player_tables));
                emit_store_box_lines(role, &mut out);
                out.push_str(&format!("ok box_withdraw {amt}\n"));
                out
            };
            save_account_snapshot(world, &name);
            out
        }
        // Thổ Địa Phù (TownPortal) — dùng chung helper try_use_town_portal
        "use_portal" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể sử dụng vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                match try_use_town_portal(
                    world,
                    &name,
                    role,
                    |stats| {
                        let has_unlimited = stats
                            .bag
                            .iter()
                            .any(|i| i.genre == ITEM_GENRE_TOWNPORTAL && i.price == 0);
                        if has_unlimited {
                            true
                        } else {
                            stats.consume_bag_genre(ITEM_GENRE_TOWNPORTAL)
                        }
                    },
                    "msg Không có Thổ Địa Phù trong hành trang! Hãy mua thêm ở Tiệm Tạp Hóa.\nfail no_portal\n",
                    |rw| format!("ok use_portal {rw}\n"),
                ) {
                    Ok(reply) => reply,
                    Err(err) => return err,
                }
            };
            save_account_snapshot(world, &name);
            out
        }
        // Quay lại bãi qua Thổ Địa Phù (`KPlayer::BackToTownPortal` `0x080c22d0`).
        "return_portal" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể quay lại khi đang giao dịch!\nfail trading\n".to_string();
            }
            let out = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                let Some(p) = role.stats.portal_pos.take() else {
                    return "msg Không có điểm quay lại của Thổ Địa Phù!\nfail no_portal_pos\n".to_string();
                };
                if p.remaining_frames <= 0 {
                    return "msg Điểm quay lại của Thổ Địa Phù đã hết hạn!\nfail portal_expired\n".to_string();
                }
                role.world = p.world;
                role.x = p.x;
                role.y = p.y;
                role.stats.set_fight_state(1);
                role.last_trap_id = 0;
                role.open_box_at = None;
                role.open_shop_at = None;
                role.open_shop_id = 0;
                role.open_ktc = false;
                role.dialog = None;
                role.stat_dirty = false;
                format!(
                    "warp {} {} {}\nmsg Quay lại vị trí Thổ Địa Phù cũ!\n{}ok return_portal {}\n",
                    p.world,
                    p.x,
                    p.y,
                    role.stats.stat_line(&world.player_tables),
                    p.world
                )
            };
            save_account_snapshot(world, &name);
            out
        }
        // Submit items to an active `GiveItemUI` dialog: `dlg_give [<uid1> <uid2> ...]`
        "dlg_give" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let uids: Vec<u32> = parts.filter_map(|p| p.parse::<u32>().ok()).collect();
            let (script, ok_cb, valid_uids) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let Some(ActiveDialog::GiveItem { script, ok_cb }) = role.dialog.take() else {
                    return "fail no_give_ui\n".to_string();
                };
                let valid: Vec<u32> = uids
                    .into_iter()
                    .filter(|uid| role.stats.bag.iter().any(|it| it.uid == *uid))
                    .collect();
                (script, ok_cb, valid)
            };
            let count = valid_uids.len();
            let call_entry = if ok_cb.is_empty() {
                "Task_Wait".to_string()
            } else {
                format!("#{ok_cb}({count})")
            };
            let res = {
                let _give_guard = crate::lua_vm::push_give_items(valid_uids);
                run_role_script(world, &name, &script, &call_entry)
            };
            let (outcome, snap) = match res {
                Ok(r) => r,
                Err(e) => return format!("fail lua {}\n", clean_line(&e)),
            };
            let (out, other_deliveries, left_world) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let prev_world = role.world;
                let prev_fight = role.stats.fight_state;
                let fight_state_set = outcome.fight_state_set;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stats = snap.stats;
                if !fight_state_set {
                    let _ = sync_world_transition_fight_state(
                        &world.safe_zones,
                        prev_world,
                        prev_fight,
                        role,
                    );
                }
                let mut out = String::new();
                out.push_str(&role.stats.inv_lines());
                out.push_str(&role.stats.stat_line(&world.player_tables));
                emit_script_outcome(
                    script.clone(),
                    outcome,
                    role,
                    &world.player_tables,
                    &world.root,
                    &world.modules,
                    &world.item_catalog,
                    &world.next_uid,
                    &mut out,
                );
                out.push_str("ok dlg_give\n");
                let left_world = if prev_world != role.world {
                    world.modules.on_map_change(world, &mut accounts, &name);
                    Some(prev_world)
                } else {
                    None
                };
                let deliveries =
                    apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
                (out, deliveries, left_world)
            };
            deliver_other_script_players(world, other_deliveries);
            if let Some(lw) = left_world {
                let now = world.frames.load(Ordering::Relaxed);
                trigger_mission_on_leave_world(world, &name, lw, now);
            }
            save_account_snapshot(world, &name);
            out
        }
        "dlg_give_cancel" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            if matches!(role.dialog, Some(ActiveDialog::GiveItem { .. })) {
                role.dialog = None;
            }
            "dlg_close\nok dlg_give_cancel\n".to_string()
        }
        "asknum" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(val) = parts.next().and_then(|v| v.parse::<i32>().ok()) else {
                return "fail asknum <value>\n".to_string();
            };
            let (script, callback) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let Some(ActiveDialog::AskNumber { script, callback, min, max }) = role.dialog.take() else {
                    return "fail no_ask_number\n".to_string();
                };
                if val < min || val > max {
                    role.dialog = Some(ActiveDialog::AskNumber { script, callback, min, max });
                    return "fail out_of_range\n".to_string();
                }
                (script, callback)
            };
            let (outcome, snap) = match run_role_script_arg(world, &name, &script, &callback, i64::from(val)) {
                Ok(r) => r,
                Err(e) => return format!("fail lua {}\n", clean_line(&e)),
            };
            let (out, other_deliveries) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let prev_world = role.world;
                let prev_fight = role.stats.fight_state;
                role.world = snap.world;
                role.x = snap.x;
                role.y = snap.y;
                role.stats = snap.stats;
                let _ = sync_world_transition_fight_state(&world.safe_zones, prev_world, prev_fight, role);
                let mut out = String::new();
                emit_script_outcome(
                    script.clone(),
                    outcome,
                    role,
                    &world.player_tables,
                    &world.root,
                    &world.modules,
                    &world.item_catalog,
                    &world.next_uid,
                    &mut out,
                );
                out.push_str("ok asknum\n");
                if prev_world != role.world {
                    world.modules.on_map_change(world, &mut accounts, &name);
                }
                let deliveries =
                    apply_other_script_players_locked(world, &mut accounts, &script, snap.others);
                (out, deliveries)
            };
            deliver_other_script_players(world, other_deliveries);
            save_account_snapshot(world, &name);
            out
        }
        "chat_filter" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_ch = parts.next().unwrap_or("");
            let channel = match raw_ch {
                "all" | "world" => "world",
                c @ ("near" | "team" | "faction" | "whisper" | "tong" | "system") => c,
                _ => return "fail bad_channel\n".to_string(),
            };
            if channel == "system" {
                return "msg Không thể tắt kênh Hệ thống!\nfail channel_never_close\n".to_string();
            }
            let enabled = match parts.next() {
                Some("1" | "on" | "true") => true,
                Some("0" | "off" | "false") => false,
                _ => return "fail chat_filter <channel> <0|1>\n".to_string(),
            };
            let bit = match channel {
                "near" => 1u32 << 0,
                "world" => 1u32 << 1,
                "team" => 1u32 << 2,
                "faction" => 1u32 << 3,
                "whisper" => 1u32 << 4,
                "tong" => 1u32 << 5,
                _ => 0,
            };
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            if enabled {
                role.muted_channels &= !bit;
            } else {
                role.muted_channels |= bit;
            }
            format!("ok chat_filter {channel} {}\n", if enabled { 1 } else { 0 })
        }
        "trade_open" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_banner = parts.collect::<Vec<_>>().join(" ");
            let is_trading = world.modules.is_busy(&name);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((mut cur_state, mut next_banner, my_world, my_x, my_y)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.menu_state, r.trade_banner.clone(), r.world, r.x, r.y))
            else {
                return "fail enter first\n".to_string();
            };
            if cur_state == crate::menu_state::MENU_STATE_NORMAL {
                let teams = world.teams.lock().expect("teams");
                if teams.is_leader_open(&name) {
                    cur_state = crate::menu_state::MENU_STATE_TEAM_OPEN;
                }
            }
            let close_team = match crate::menu_state::apply_trade_open(
                &mut cur_state,
                &mut next_banner,
                &raw_banner,
                is_trading,
                false,
            ) {
                Ok(c) => c,
                Err(msg) => return format!("msg {msg}\nfail trade_open\n"),
            };
            // Close open team recruitment BEFORE setting state 2 so `Effect::MenuState(0)`
            // never clobbers `role.menu_state = 2` or arrives after `menu_state <id> 2`.
            let mut prefix = String::new();
            if close_team {
                let mut teams = world.teams.lock().expect("teams");
                let fx = teams.close_open_if_leader(&name);
                let mut people = crate::team::People::new(&mut accounts);
                crate::team::apply(&mut people, &mut teams, &world.player_tables, fx);
                if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    for ev in me.pending_events.drain(..) {
                        prefix.push_str(&ev);
                        prefix.push('\n');
                    }
                }
            }
            if let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                role.menu_state = cur_state;
                role.trade_banner = next_banner.clone();
            }
            let line = crate::menu_state::format_menu_state_line(crate::team::fnv1a(&name), cur_state, &next_banner);
            for (acct_name, acct) in accounts.iter_mut() {
                if acct_name == &name {
                    continue;
                }
                if let Some(other) = acct.role.as_mut() {
                    if other.world == my_world && in_sync_region(my_x, my_y, other.x, other.y) {
                        other.pending_events.push(line.clone());
                    }
                }
            }
            format!("{prefix}{line}\nok trade_open\n")
        }
        "trade_close_flag" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let is_trading = world.modules.is_busy(&name);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            if let Err(msg) = crate::menu_state::apply_trade_close(
                &mut role.menu_state,
                &mut role.trade_banner,
                is_trading,
            ) {
                return format!("msg {msg}\nfail trade_close_flag\n");
            }
            let (my_world, my_x, my_y) = (role.world, role.x, role.y);
            let line = crate::menu_state::format_menu_state_line(crate::team::fnv1a(&name), 0, "");
            for (acct_name, acct) in accounts.iter_mut() {
                if acct_name == &name {
                    continue;
                }
                if let Some(other) = acct.role.as_mut() {
                    if other.world == my_world && in_sync_region(my_x, my_y, other.x, other.y) {
                        other.pending_events.push(line.clone());
                    }
                }
            }
            format!("{line}\nok trade_close_flag\n")
        }
        "viewequip" => {
            const VIEW_EQUIP_COOLDOWN_FRAMES: u64 = 29; // `m_nLoopRate - m_nViewEquipTime > 0x1d`
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(target_id) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
                return "fail viewequip_usage\n".to_string();
            };
            let now = world.frames.load(Ordering::Relaxed);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((my_world, my_x, my_y, last_view)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.world, r.x, r.y, r.last_view_equip_frame))
            else {
                return "fail enter first\n".to_string();
            };
            if last_view.is_some_and(|t| now.saturating_sub(t) <= VIEW_EQUIP_COOLDOWN_FRAMES) {
                return "msg Bạn xem trang bị quá nhanh, vui lòng chờ giây lát!\nfail viewequip_cooldown\n".to_string();
            }
            if target_id == crate::team::fnv1a(&name) {
                return "fail viewequip_self\n".to_string();
            }
            let Some((target_acct, target_role)) = accounts
                .iter()
                .find(|(k, a)| {
                    a.role.as_ref().is_some_and(|r| {
                        (a.active_session.is_some() || r.is_simbot) && crate::team::fnv1a(k) == target_id
                    })
                })
                .and_then(|(k, a)| a.role.as_ref().map(|r| (k.clone(), r)))
            else {
                return "fail target_not_found\n".to_string();
            };
            if target_acct == name {
                return "fail viewequip_self\n".to_string();
            }
            if target_role.world != my_world || !in_sync_region(my_x, my_y, target_role.x, target_role.y) {
                return "msg Đối phương ở quá xa!\nfail out_of_range\n".to_string();
            }
            let pk_display = if target_role.stats.pk_value < 5 {
                0
            } else {
                target_role.stats.pk_value.clamp(5, 10)
            };
            let mate_wire = if target_role.stats.mate_name.trim().is_empty() {
                "-".to_string()
            } else {
                crate::team::wire_name(&target_role.stats.mate_name)
            };
            let mut out = format!(
                "equip_view_begin {} {} {} {} {} {} {} {}\n",
                target_id,
                crate::team::wire_name(&target_role.name),
                target_role.stats.level,
                target_role.stats.series,
                target_role.stats.sex,
                target_role.stats.world_stat,
                pk_display,
                mate_wire,
            );
            for (slot, it) in target_role.stats.equipped.iter().enumerate() {
                if let Some(item) = it {
                    let active = target_role.stats.equip_active_count(slot);
                    out.push_str(&format!("equip_view_item {} {}\n", slot, item.protocol_fields(active)));
                }
            }
            out.push_str("equip_view_end\nok viewequip\n");
            if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                me.last_view_equip_frame = Some(now);
            }
            out
        }
        "tong_open" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                return "fail enter first\n".to_string();
            };
            let tong_name = role.stats.tong_name.clone();
            drop(accounts);
            let mgr = world.tongs.lock().expect("tongs");
            if tong_name.is_empty() {
                "tong_none\nok tong_open\n".to_string()
            } else {
                let mut out = mgr.format_state_lines(&tong_name).join("\n");
                out.push_str("\nok tong_open\n");
                out
            }
        }
        "tong_create" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(camp) = parts.next().and_then(|s| s.parse::<i32>().ok()) else {
                return "msg Cú pháp: tong_create <1|2|3> <tên bang>\nfail tong_create_usage\n".to_string();
            };
            let raw_name = parts.collect::<Vec<_>>().join(" ");
            let tong_name = crate::tong::decode_wire_name(&raw_name);
            let trading = world.modules.is_busy(&name);
            let goddess = world.goddess.clone();
            let (out, saved) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let mut mgr = world.tongs.lock().expect("tongs");
                match mgr.create_tong(goddess.as_deref(), role, camp, &tong_name, trading) {
                    Ok(t) => {
                        let mut out = mgr.format_state_lines(&t.name).join("\n");
                        out.push('\n');
                        out.push_str(&role.stats.stat_line(&world.player_tables));
                        out.push_str(&format!(
                            "msg Đã thành lập bang hội [{}]!\nok tong_create\n",
                            t.name
                        ));
                        (out, true)
                    }
                    Err(err) => (format!("msg {err}\nfail tong_create {}\n", err.code), false),
                }
            };
            if saved {
                save_account_snapshot(world, &name);
            }
            out
        }
        "tong_invite_bot" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_target = parts.collect::<Vec<_>>().join(" ");
            let target_name = crate::tong::decode_wire_name(&raw_target);
            if target_name.is_empty() {
                return "msg Cú pháp: tong_invite_bot <tên bot>\nfail tong_invite_bot_usage\n".to_string();
            }
            let goddess = world.goddess.clone();
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((actor_name, actor_tong)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.name.clone(), r.stats.tong_name.clone()))
            else {
                return "fail enter first\n".to_string();
            };
            let Some(bot_acct) = crate::tong::find_online_acct_by_name(&accounts, &target_name) else {
                return "msg Không tìm thấy bot này đang trực tuyến!\nfail target_offline\n".to_string();
            };
            let Some(bot_role) = accounts.get_mut(&bot_acct).and_then(|a| a.role.as_mut()) else {
                return "fail target_offline\n".to_string();
            };
            let mut mgr = world.tongs.lock().expect("tongs");
            match mgr.invite_bot_to_tong(goddess.as_deref(), &actor_name, &actor_tong, bot_role) {
                Ok(t) => {
                    let snap = mgr.format_state_lines(&t.name).join("\n");
                    let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                    drop(mgr);
                    for mn in member_names {
                        if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                            if ma != name {
                                if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                    mr.pending_events.push(snap.clone());
                                }
                            }
                        }
                    }
                    format!("{snap}\nmsg Đã mời bot [{target_name}] vào bang hội.\nok tong_invite_bot\n")
                }
                Err(err) => format!("msg {err}\nfail tong_invite_bot {}\n", err.code),
            }
        }
        "tong_apply" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_name = parts.collect::<Vec<_>>().join(" ");
            let tong_name = crate::tong::decode_wire_name(&raw_name);
            let trading = world.modules.is_busy(&name);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                return "fail enter first\n".to_string();
            };
            let applicant_name = role.name.clone();
            let mut mgr = world.tongs.lock().expect("tongs");
            match mgr.apply_join(&tong_name, role, trading) {
                Ok(()) => {
                    let officers: Vec<String> = mgr
                        .get(&tong_name)
                        .map(|t| {
                            t.members
                                .iter()
                                .filter(|m| crate::tong::can_manage_applications(m.figure))
                                .map(|m| m.name.clone())
                                .collect()
                        })
                        .unwrap_or_default();
                    let snap = mgr.format_state_lines(&tong_name).join("\n");
                    drop(mgr);
                    for officer in officers {
                        if let Some(oa) = crate::tong::find_online_acct_by_name(&accounts, &officer) {
                            if let Some(orole) = accounts.get_mut(&oa).and_then(|a| a.role.as_mut()) {
                                orole.pending_events.push(snap.clone());
                                orole.pending_msgs.push(format!("[{applicant_name}] xin gia nhập bang hội."));
                            }
                        }
                    }
                    format!("msg Đã gửi đơn xin gia nhập bang [{tong_name}].\nok tong_apply\n")
                }
                Err(err) => format!("msg {err}\nfail tong_apply {}\n", err.code),
            }
        }
        "tong_approve" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_target = parts.collect::<Vec<_>>().join(" ");
            let target_name = crate::tong::decode_wire_name(&raw_target);
            let goddess = world.goddess.clone();
            let (out, save_target) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some((actor_name, actor_tong, actor_world)) = accounts
                    .get(&name)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| (r.name.clone(), r.stats.tong_name.clone(), r.world))
                else {
                    return "fail enter first\n".to_string();
                };
                let Some(target_acct) = crate::tong::find_online_acct_by_name(&accounts, &target_name) else {
                    return "msg Người chơi này hiện không trực tuyến!\nfail target_offline\n".to_string();
                };
                let target_trading = world.modules.is_busy(&target_acct);
                let Some(target_role) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) else {
                    return "fail target_offline\n".to_string();
                };
                let mut mgr = world.tongs.lock().expect("tongs");
                match mgr.approve_apply(
                    goddess.as_deref(),
                    &actor_name,
                    &actor_tong,
                    &target_name,
                    target_role,
                    target_trading,
                    actor_world,
                ) {
                    Ok(t) => {
                        let snap = mgr.format_state_lines(&t.name).join("\n");
                        let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                        drop(mgr);
                        for mn in member_names {
                            if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                                if ma != name {
                                    if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                        mr.pending_events.push(snap.clone());
                                    }
                                }
                            }
                        }
                        if let Some(tr) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) {
                            tr.pending_msgs.push(format!("Bạn đã gia nhập bang hội [{}]!", t.name));
                        }
                        (format!("{snap}\nok tong_approve\n"), Some(target_acct))
                    }
                    Err(err) => (format!("msg {err}\nfail tong_approve {}\n", err.code), None),
                }
            };
            if let Some(ta) = save_target {
                save_account_snapshot(world, &ta);
            }
            out
        }
        "tong_reject" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_target = parts.collect::<Vec<_>>().join(" ");
            let target_name = crate::tong::decode_wire_name(&raw_target);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((actor_name, actor_tong)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.name.clone(), r.stats.tong_name.clone()))
            else {
                return "fail enter first\n".to_string();
            };
            let mut mgr = world.tongs.lock().expect("tongs");
            match mgr.reject_apply(&actor_name, &actor_tong, &target_name) {
                Ok(()) => {
                    let snap = mgr.format_state_lines(&actor_tong).join("\n");
                    let member_names: Vec<String> = mgr
                        .get(&actor_tong)
                        .map(|t| t.members.iter().map(|m| m.name.clone()).collect())
                        .unwrap_or_default();
                    drop(mgr);
                    for mn in member_names {
                        if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                            if ma != name {
                                if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                    mr.pending_events.push(snap.clone());
                                }
                            }
                        }
                    }
                    format!("{snap}\nok tong_reject\n")
                }
                Err(err) => format!("msg {err}\nfail tong_reject {}\n", err.code),
            }
        }
        "tong_leave" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let goddess = world.goddess.clone();
            let (out, saved) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                let mut mgr = world.tongs.lock().expect("tongs");
                match mgr.leave_tong(goddess.as_deref(), role) {
                    Ok(t) => {
                        let stat = role.stats.stat_line(&world.player_tables);
                        let snap = mgr.format_state_lines(&t.name).join("\n");
                        let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                        drop(mgr);
                        for mn in member_names {
                            if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                                if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                    mr.pending_events.push(snap.clone());
                                }
                            }
                        }
                        (
                            format!("tong_none\n{stat}msg Bạn đã rời khỏi bang hội.\nok tong_leave\n"),
                            true,
                        )
                    }
                    Err(err) => (format!("msg {err}\nfail tong_leave {}\n", err.code), false),
                }
            };
            if saved {
                save_account_snapshot(world, &name);
            }
            out
        }
        "tong_kick" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_target = parts.collect::<Vec<_>>().join(" ");
            let target_name = crate::tong::decode_wire_name(&raw_target);
            let goddess = world.goddess.clone();
            let (out, save_target) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some((actor_name, actor_tong)) = accounts
                    .get(&name)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| (r.name.clone(), r.stats.tong_name.clone()))
                else {
                    return "fail enter first\n".to_string();
                };
                let target_acct = crate::tong::find_online_acct_by_name(&accounts, &target_name);
                let mut mgr = world.tongs.lock().expect("tongs");
                let res = if let Some(ta) = target_acct.as_deref() {
                    let target_role = accounts.get_mut(ta).and_then(|a| a.role.as_mut());
                    mgr.kick_member(goddess.as_deref(), &actor_name, &actor_tong, &target_name, target_role)
                } else {
                    mgr.kick_member(goddess.as_deref(), &actor_name, &actor_tong, &target_name, None)
                };
                match res {
                    Ok(t) => {
                        let snap = mgr.format_state_lines(&t.name).join("\n");
                        let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                        drop(mgr);
                        if let Some(ta) = target_acct.as_deref() {
                            if let Some(tr) = accounts.get_mut(ta).and_then(|a| a.role.as_mut()) {
                                tr.pending_events.push("tong_none".to_string());
                                tr.pending_msgs.push(format!("Bạn đã bị mời rời khỏi bang [{}].", t.name));
                            }
                        }
                        for mn in member_names {
                            if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                                if ma != name {
                                    if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                        mr.pending_events.push(snap.clone());
                                    }
                                }
                            }
                        }
                        (format!("{snap}\nok tong_kick\n"), target_acct)
                    }
                    Err(err) => (format!("msg {err}\nfail tong_kick {}\n", err.code), None),
                }
            };
            if let Some(ta) = save_target {
                save_account_snapshot(world, &ta);
            }
            out
        }
        "tong_appoint" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(target_tok) = parts.next() else {
                return "fail tong_appoint_usage\n".to_string();
            };
            let Some(rank_u8) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
                return "fail tong_appoint_usage\n".to_string();
            };
            let Some(new_fig) = jx_role::TongFigure::from_u8(rank_u8) else {
                return "msg Chức vụ không hợp lệ!\nfail invalid_figure\n".to_string();
            };
            let target_name = crate::tong::decode_wire_name(target_tok);
            let goddess = world.goddess.clone();
            let (out, save_target) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some((actor_name, actor_tong)) = accounts
                    .get(&name)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| (r.name.clone(), r.stats.tong_name.clone()))
                else {
                    return "fail enter first\n".to_string();
                };
                let target_acct = crate::tong::find_online_acct_by_name(&accounts, &target_name);
                let mut mgr = world.tongs.lock().expect("tongs");
                let res = if let Some(ta) = target_acct.as_deref() {
                    let target_role = accounts.get_mut(ta).and_then(|a| a.role.as_mut());
                    mgr.appoint_member(goddess.as_deref(), &actor_name, &actor_tong, &target_name, new_fig, None, target_role)
                } else {
                    mgr.appoint_member(goddess.as_deref(), &actor_name, &actor_tong, &target_name, new_fig, None, None)
                };
                match res {
                    Ok(t) => {
                        let snap = mgr.format_state_lines(&t.name).join("\n");
                        let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                        drop(mgr);
                        for mn in member_names {
                            if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                                if ma != name {
                                    if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                        mr.pending_events.push(snap.clone());
                                    }
                                }
                            }
                        }
                        (format!("{snap}\nok tong_appoint\n"), target_acct)
                    }
                    Err(err) => (format!("msg {err}\nfail tong_appoint {}\n", err.code), None),
                }
            };
            if let Some(ta) = save_target {
                save_account_snapshot(world, &ta);
            }
            out
        }
        "tong_transfer" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw_target = parts.collect::<Vec<_>>().join(" ");
            let target_name = crate::tong::decode_wire_name(&raw_target);
            let goddess = world.goddess.clone();
            let (out, save_accts) = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(actor_tong) = accounts
                    .get(&name)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| r.stats.tong_name.clone())
                else {
                    return "fail enter first\n".to_string();
                };
                let target_acct = crate::tong::find_online_acct_by_name(&accounts, &target_name);
                let mut mgr = world.tongs.lock().expect("tongs");
                let res = if let Some(ta) = target_acct.as_deref().filter(|ta| *ta != name.as_str()) {
                    let [Some(actor_acc), Some(target_acc)] = accounts.get_disjoint_mut([name.as_str(), ta]) else {
                        return "fail enter first\n".to_string();
                    };
                    let (Some(actor_role), target_role) = (actor_acc.role.as_mut(), target_acc.role.as_mut()) else {
                        return "fail enter first\n".to_string();
                    };
                    mgr.transfer_master(goddess.as_deref(), actor_role, &actor_tong, &target_name, target_role)
                } else {
                    let Some(actor_role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                        return "fail enter first\n".to_string();
                    };
                    mgr.transfer_master(goddess.as_deref(), actor_role, &actor_tong, &target_name, None)
                };
                match res {
                    Ok(t) => {
                        let snap = mgr.format_state_lines(&t.name).join("\n");
                        let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                        drop(mgr);
                        for mn in member_names {
                            if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                                if ma != name {
                                    if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                        mr.pending_events.push(snap.clone());
                                    }
                                }
                            }
                        }
                        let mut to_save = vec![name.clone()];
                        if let Some(ta) = target_acct.filter(|ta| *ta != name) {
                            to_save.push(ta);
                        }
                        (format!("{snap}\nok tong_transfer\n"), to_save)
                    }
                    Err(err) => (format!("msg {err}\nfail tong_transfer {}\n", err.code), Vec::new()),
                }
            };
            for a in save_accts {
                save_account_snapshot(world, &a);
            }
            out
        }
        "tong_recruit" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(flag) = parts.next().and_then(|s| match s {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            }) else {
                return "fail tong_recruit_usage\n".to_string();
            };
            let goddess = world.goddess.clone();
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((actor_name, actor_tong)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.name.clone(), r.stats.tong_name.clone()))
            else {
                return "fail enter first\n".to_string();
            };
            let mut mgr = world.tongs.lock().expect("tongs");
            match mgr.set_recruiting(goddess.as_deref(), &actor_name, &actor_tong, flag) {
                Ok(t) => {
                    let snap = mgr.format_state_lines(&t.name).join("\n");
                    let member_names: Vec<String> = t.members.iter().map(|m| m.name.clone()).collect();
                    drop(mgr);
                    for mn in member_names {
                        if let Some(ma) = crate::tong::find_online_acct_by_name(&accounts, &mn) {
                            if ma != name {
                                if let Some(mr) = accounts.get_mut(&ma).and_then(|a| a.role.as_mut()) {
                                    mr.pending_events.push(snap.clone());
                                }
                            }
                        }
                    }
                    format!("{snap}\nok tong_recruit\n")
                }
                Err(err) => format!("msg {err}\nfail tong_recruit {}\n", err.code),
            }
        }
        "friend_list" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get(&name).and_then(|a| a.role.as_ref()) else {
                return "fail enter first\n".to_string();
            };
            let mut out = crate::social::format_sync_lines(role, &accounts).join("\n");
            out.push_str("\nok friend_list\n");
            out
        }
        "friend_invite" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let target_raw = parts.collect::<Vec<_>>().join(" ");
            let target_q = target_raw.trim();
            if target_q.is_empty() {
                return "msg Hãy nhập tên người chơi cần kết bạn!\nfail friend_usage\n".to_string();
            }
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((my_name, my_social)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| (r.name.clone(), r.stats.social.clone()))
            else {
                return "fail enter first\n".to_string();
            };
            if target_q == my_name || crate::social::decode_wire_token(target_q) == my_name {
                return "msg Không thể tự kết bạn với chính mình!\nfail friend_self\n".to_string();
            }
            let Some((target_acct, target_name)) =
                crate::social::find_online_player_acct(&accounts, target_q, &name)
            else {
                return format!(
                    "msg Người chơi {target_q} hiện không trực tuyến hoặc không tồn tại!\nfail target_offline\n"
                );
            };
            if crate::social::is_friend(&my_social, &target_name) {
                return format!("msg {target_name} đã có trong danh sách hảo hữu!\nfail already_friend\n");
            }
            if crate::social::blocks_communication(&my_social, &target_name) {
                return format!(
                    "msg Bạn đang chặn {target_name} trong sổ bìa đen, hãy gỡ chặn trước!\nfail blacklisted\n"
                );
            }
            let target_blocks = accounts
                .get(&target_acct)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| crate::social::blocks_communication(&r.stats.social, &my_name));
            if target_blocks {
                return "msg Đối phương từ chối nhận lời mời kết bạn từ bạn!\nfail blacklisted\n"
                    .to_string();
            }
            world
                .social
                .lock()
                .expect("social")
                .record_invite(&my_name, &target_name);
            if let Some(t) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) {
                t.pending_events.push(format!(
                    "friend_invited {}",
                    crate::social::wire_token(&my_name)
                ));
                t.pending_msgs
                    .push(format!("{my_name} hy vọng cùng với Bạn trở thành hảo hữu"));
            }
            format!("msg Đã gửi lời mời kết bạn tới {target_name}.\nok friend_invite\n")
        }
        "friend_accept" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let req_raw = parts.collect::<Vec<_>>().join(" ");
            let req_q = req_raw.trim();
            if req_q.is_empty() {
                return "fail friend_usage\n".to_string();
            }
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(my_name) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| r.name.clone())
            else {
                return "fail enter first\n".to_string();
            };
            let Some((req_acct, req_name)) =
                crate::social::find_online_player_acct(&accounts, req_q, &name)
            else {
                return "msg Người mời hiện không trực tuyến!\nfail target_offline\n".to_string();
            };
            let has_invite = world
                .social
                .lock()
                .expect("social")
                .take_invite(&req_name, &my_name);
            if !has_invite {
                return "msg Không tìm thấy lời mời kết bạn đang chờ!\nfail no_invite\n".to_string();
            }
            let my_blocked = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| crate::social::blocks_communication(&r.stats.social, &req_name));
            let req_blocked = accounts
                .get(&req_acct)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| crate::social::blocks_communication(&r.stats.social, &my_name));
            if my_blocked || req_blocked {
                return "msg Không thể kết bạn do một trong hai bên đang nằm trong sổ bìa đen!\nfail blacklisted\n"
                    .to_string();
            }
            let req_visible = accounts
                .get(&req_acct)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| !r.stats.social.invisible);
            let my_visible = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| !r.stats.social.invisible);
            let req_full = accounts
                .get(&req_acct)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| {
                    !crate::social::is_friend(&r.stats.social, &my_name)
                        && r.stats.social.friends.len() >= crate::social::MAX_SOCIAL_ENTRIES
                });
            if req_full {
                return format!("msg Danh sách hảo hữu của {req_name} đã đầy!\nfail friends_full\n");
            }
            let me_was_enemy = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| crate::social::is_enemy(&r.stats.social, &req_name));
            let req_was_enemy = accounts
                .get(&req_acct)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| crate::social::is_enemy(&r.stats.social, &my_name));
            let add_me = accounts
                .get_mut(&name)
                .and_then(|a| a.role.as_mut())
                .map(|r| {
                    let res = crate::social::add_friend(
                        &mut r.stats.social,
                        &req_name,
                        crate::social::DEFAULT_FRIEND_GROUP,
                    );
                    if res.is_ok() {
                        r.stat_dirty = true;
                    }
                    res
                });
            if let Some(Err(code)) = add_me {
                return format!("msg Danh sách hảo hữu đã đầy!\nfail {code}\n");
            }
            let add_req = accounts
                .get_mut(&req_acct)
                .and_then(|a| a.role.as_mut())
                .map(|r| {
                    let res = crate::social::add_friend(
                        &mut r.stats.social,
                        &my_name,
                        crate::social::DEFAULT_FRIEND_GROUP,
                    );
                    if res.is_ok() {
                        r.stat_dirty = true;
                    }
                    res
                });
            if let Some(Err(code)) = add_req {
                if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    crate::social::remove_friend(&mut me.stats.social, &req_name);
                }
                return format!("msg Danh sách hảo hữu của {req_name} đã đầy!\nfail {code}\n");
            }
            world
                .social
                .lock()
                .expect("social")
                .clear_pending_delete_pair(&my_name, &req_name);
            let grp_tok = crate::social::wire_token(crate::social::DEFAULT_FRIEND_GROUP);
            let req_ev = format!(
                "friend_added {} {grp_tok} {}",
                crate::social::wire_token(&my_name),
                if my_visible { 1 } else { 0 }
            );
            if let Some(req) = accounts.get_mut(&req_acct).and_then(|a| a.role.as_mut()) {
                if req_was_enemy {
                    req.pending_events
                        .push(format!("enemy_removed {}", crate::social::wire_token(&my_name)));
                }
                req.pending_events.push(req_ev);
                req.pending_msgs
                    .push(format!("Bạn đã {my_name} trở thành bằng hữu!"));
            }
            let my_ev = format!(
                "friend_added {} {grp_tok} {}",
                crate::social::wire_token(&req_name),
                if req_visible { 1 } else { 0 }
            );
            let mut out = String::new();
            if me_was_enemy {
                out.push_str(&format!(
                    "enemy_removed {}\n",
                    crate::social::wire_token(&req_name)
                ));
            }
            out.push_str(&format!(
                "{my_ev}\nmsg Bạn đã {req_name} trở thành bằng hữu!\nok friend_accept\n"
            ));
            out
        }
        "friend_refuse" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let req_raw = parts.collect::<Vec<_>>().join(" ");
            let req_q = req_raw.trim();
            if req_q.is_empty() {
                return "fail friend_usage\n".to_string();
            }
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(my_name) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| r.name.clone())
            else {
                return "fail enter first\n".to_string();
            };
            let resolved = crate::social::find_online_player_acct(&accounts, req_q, &name);
            let req_name = resolved
                .as_ref()
                .map(|(_, rn)| rn.clone())
                .unwrap_or_else(|| crate::social::decode_wire_token(req_q));
            if !world
                .social
                .lock()
                .expect("social")
                .take_invite(&req_name, &my_name)
            {
                return "msg Không tìm thấy lời mời kết bạn đang chờ!\nfail no_invite\n".to_string();
            }
            if let Some((req_acct, _)) = resolved {
                if let Some(req) = accounts.get_mut(&req_acct).and_then(|a| a.role.as_mut()) {
                    req.pending_events.push(format!(
                        "friend_refused {}",
                        crate::social::wire_token(&my_name)
                    ));
                    req.pending_msgs
                        .push(format!("{my_name} cự tuyệt xin làm bằng hữu"));
                }
            }
            format!("msg Đã từ chối lời mời kết bạn của {req_name}.\nok friend_refuse\n")
        }
        "friend_delete" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let target_raw = parts.collect::<Vec<_>>().join(" ");
            let target_q = target_raw.trim();
            if target_q.is_empty() {
                return "fail friend_usage\n".to_string();
            }
            let target_decoded = crate::social::decode_wire_token(target_q);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((my_name, removed_name)) = accounts
                .get_mut(&name)
                .and_then(|a| a.role.as_mut())
                .map(|r| {
                    let exact = r
                        .stats
                        .social
                        .friends
                        .iter()
                        .find(|f| f.name == target_q || f.name == target_decoded)
                        .map(|f| f.name.clone());
                    if let Some(ref tn) = exact {
                        crate::social::remove_friend(&mut r.stats.social, tn);
                        r.stat_dirty = true;
                    }
                    (r.name.clone(), exact)
                })
            else {
                return "fail enter first\n".to_string();
            };
            let Some(target_name) = removed_name else {
                return "msg Người chơi này không có trong danh sách hảo hữu!\nfail friend_not_found\n"
                    .to_string();
            };
            if let Some((target_acct, _)) =
                crate::social::find_online_player_acct(&accounts, &target_name, &name)
            {
                if let Some(t) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) {
                    if crate::social::remove_friend(&mut t.stats.social, &my_name) {
                        t.stat_dirty = true;
                    }
                    t.pending_events.push(format!(
                        "friend_removed {}",
                        crate::social::wire_token(&my_name)
                    ));
                    t.pending_msgs
                        .push(format!("{my_name} cùng Bạn hủy bỏ mối quan hệ bằng hữu!"));
                }
            } else {
                world
                    .social
                    .lock()
                    .expect("social")
                    .queue_offline_delete(&target_name, &my_name);
            }
            format!(
                "friend_removed {}\nmsg {target_name} bị lược bỏ rồi!\nok friend_delete\n",
                crate::social::wire_token(&target_name)
            )
        }
        "friend_group_add" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw = parts.collect::<Vec<_>>().join(" ");
            let grp = crate::social::decode_wire_token(&raw);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            match crate::social::add_group(&mut role.stats.social, &grp) {
                Ok(()) => {
                    role.stat_dirty = true;
                    format!(
                        "friend_group {}\nok friend_group_add\n",
                        crate::social::wire_token(&grp)
                    )
                }
                Err(code) => format!("msg Không thể tạo nhóm bạn ({code})!\nfail {code}\n"),
            }
        }
        "friend_group_rename" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(old_tok) = parts.next() else {
                return "fail friend_group_rename <old> <new>\n".to_string();
            };
            let Some(new_tok) = parts.next() else {
                return "fail friend_group_rename <old> <new>\n".to_string();
            };
            let old_name = crate::social::decode_wire_token(old_tok);
            let new_name = crate::social::decode_wire_token(new_tok);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            match crate::social::rename_group(&mut role.stats.social, &old_name, &new_name) {
                Ok(()) => {
                    role.stat_dirty = true;
                    format!(
                        "friend_group_renamed {} {}\nok friend_group_rename\n",
                        crate::social::wire_token(&old_name),
                        crate::social::wire_token(&new_name)
                    )
                }
                Err(code) => format!("msg Không thể đổi tên nhóm bạn ({code})!\nfail {code}\n"),
            }
        }
        "friend_group_delete" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw = parts.collect::<Vec<_>>().join(" ");
            let grp = crate::social::decode_wire_token(&raw);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            match crate::social::delete_group(&mut role.stats.social, &grp) {
                Ok(()) => {
                    role.stat_dirty = true;
                    format!(
                        "friend_group_deleted {}\nok friend_group_delete\n",
                        crate::social::wire_token(&grp)
                    )
                }
                Err(code) => format!("msg Không thể xóa nhóm bạn ({code})!\nfail {code}\n"),
            }
        }
        "friend_move" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(friend_tok) = parts.next() else {
                return "fail friend_move <friend> <group>\n".to_string();
            };
            let grp_raw = parts.collect::<Vec<_>>().join(" ");
            let friend_name = crate::social::decode_wire_token(friend_tok);
            let grp = crate::social::decode_wire_token(&grp_raw);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            let exact_friend = role
                .stats
                .social
                .friends
                .iter()
                .find(|f| f.name == friend_tok || f.name == friend_name)
                .map(|f| f.name.clone())
                .unwrap_or(friend_name);
            match crate::social::move_friend_to_group(&mut role.stats.social, &exact_friend, &grp) {
                Ok(()) => {
                    role.stat_dirty = true;
                    format!(
                        "friend_moved {} {}\nok friend_move\n",
                        crate::social::wire_token(&exact_friend),
                        crate::social::wire_token(&grp)
                    )
                }
                Err(code) => format!("msg Không thể chuyển nhóm bạn ({code})!\nfail {code}\n"),
            }
        }
        "blacklist_add" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw = parts.collect::<Vec<_>>().join(" ");
            let q = raw.trim();
            if q.is_empty() {
                return "fail blacklist_usage\n".to_string();
            }
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(my_name) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| r.name.clone())
            else {
                return "fail enter first\n".to_string();
            };
            let target_name = crate::social::find_online_player_acct(&accounts, q, &name)
                .map(|(_, rn)| rn)
                .unwrap_or_else(|| crate::social::decode_wire_token(q));
            if target_name == my_name {
                return "msg Không thể tự đưa mình vào sổ bìa đen!\nfail blacklist_self\n"
                    .to_string();
            }
            let was_friend = accounts
                .get_mut(&name)
                .and_then(|a| a.role.as_mut())
                .map(|r| {
                    let removed = crate::social::remove_friend(&mut r.stats.social, &target_name);
                    let res = crate::social::add_blacklist(&mut r.stats.social, &target_name);
                    if res.is_ok() || removed {
                        r.stat_dirty = true;
                    }
                    (removed, res)
                });
            let Some((removed, add_res)) = was_friend else {
                return "fail enter first\n".to_string();
            };
            match add_res {
                Ok(added) => {
                    if removed {
                        if let Some((target_acct, _)) =
                            crate::social::find_online_player_acct(&accounts, &target_name, &name)
                        {
                            if let Some(t) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) {
                                if crate::social::remove_friend(&mut t.stats.social, &my_name) {
                                    t.stat_dirty = true;
                                }
                                t.pending_events.push(format!(
                                    "friend_removed {}",
                                    crate::social::wire_token(&my_name)
                                ));
                            }
                        } else {
                            world
                                .social
                                .lock()
                                .expect("social")
                                .queue_offline_delete(&target_name, &my_name);
                        }
                    }
                    if added {
                        format!(
                            "blacklist_added {}\nmsg Đã thêm {target_name} vào sổ bìa đen.\nok blacklist_add\n",
                            crate::social::wire_token(&target_name)
                        )
                    } else {
                        format!("msg {target_name} đã ở trong sổ bìa đen!\nok blacklist_add\n")
                    }
                }
                Err(code) => format!("msg Sổ bìa đen đã đầy!\nfail {code}\n"),
            }
        }
        "blacklist_remove" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw = parts.collect::<Vec<_>>().join(" ");
            let q = raw.trim();
            if q.is_empty() {
                return "fail blacklist_usage\n".to_string();
            }
            let decoded = crate::social::decode_wire_token(q);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            let exact = role
                .stats
                .social
                .blacklist
                .iter()
                .find(|n| n.as_str() == q || n.as_str() == decoded)
                .cloned();
            let Some(target_name) = exact else {
                return "msg Người chơi này không có trong sổ bìa đen!\nfail blacklist_not_found\n"
                    .to_string();
            };
            crate::social::remove_blacklist(&mut role.stats.social, &target_name);
            role.stat_dirty = true;
            format!(
                "blacklist_removed {}\nmsg Đã gỡ {target_name} khỏi sổ bìa đen.\nok blacklist_remove\n",
                crate::social::wire_token(&target_name)
            )
        }
        "enemy_delete" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let raw = parts.collect::<Vec<_>>().join(" ");
            let q = raw.trim();
            if q.is_empty() {
                return "fail enemy_usage\n".to_string();
            }
            let decoded = crate::social::decode_wire_token(q);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                return "fail enter first\n".to_string();
            };
            let exact = role
                .stats
                .social
                .enemies
                .iter()
                .find(|n| n.as_str() == q || n.as_str() == decoded)
                .cloned();
            let Some(target_name) = exact else {
                return "msg Người chơi này không có trong danh sách cừu nhân!\nfail enemy_not_found\n"
                    .to_string();
            };
            crate::social::remove_enemy(&mut role.stats.social, &target_name);
            role.stat_dirty = true;
            format!(
                "enemy_removed {}\nmsg Đã xóa {target_name} khỏi danh sách cừu nhân.\nok enemy_delete\n",
                crate::social::wire_token(&target_name)
            )
        }
        "friend_invisible" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let invisible = match parts.next() {
                Some("1" | "on" | "true") => true,
                Some("0" | "off" | "false") => false,
                _ => return "fail friend_invisible <0|1>\n".to_string(),
            };
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((my_name, changed)) = accounts
                .get_mut(&name)
                .and_then(|a| a.role.as_mut())
                .map(|r| {
                    let prev = r.stats.social.invisible;
                    r.stats.social.invisible = invisible;
                    if prev != invisible {
                        r.stat_dirty = true;
                    }
                    (r.name.clone(), prev != invisible)
                })
            else {
                return "fail enter first\n".to_string();
            };
            if changed {
                crate::social::notify_presence_change(&mut accounts, &name, &my_name, !invisible);
            }
            format!(
                "friend_invisible {}\nok friend_invisible {}\n",
                if invisible { 1 } else { 0 },
                if invisible { 1 } else { 0 }
            )
        }
        "say" | "saylinks" => {
            const MAX_CHAT_LEN_BYTES: usize = 255;
            const CHAT_COOLDOWN_TICKS: u64 = 20;
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let channel = match parts.next().unwrap_or("world") {
                "all" | "world" => "world",
                c @ ("near" | "whisper" | "team" | "tong" | "faction") => c,
                _ => "world",
            };
            let channel_bit = match channel {
                "near" => 1u32 << 0,
                "world" => 1u32 << 1,
                "team" => 1u32 << 2,
                "faction" => 1u32 << 3,
                "whisper" => 1u32 << 4,
                "tong" => 1u32 << 5,
                _ => 0,
            };
            let (whisper_target, text) = if channel == "whisper" {
                let Some(target) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
                    return "msg Hãy nhập tên người nhận mật ngữ!\nfail whisper_usage\n".to_string();
                };
                (Some(target.to_string()), parts.collect::<Vec<_>>().join(" "))
            } else {
                (None, parts.collect::<Vec<_>>().join(" "))
            };
            if text.trim().is_empty() {
                return "ok say\n".to_string();
            }
            let clean = clean_line(&text);
            let linked = if verb == "saylinks" {
                match jx_data::chat_link::split_draft(&clean) {
                    Some(parts) => Some(parts),
                    None => return "fail invalid_item_link\n".to_string(),
                }
            } else { None };
            if (linked.is_none() && clean.len() > MAX_CHAT_LEN_BYTES) || clean.len() > 2048 {
                return "msg Tin nhắn quá dài (tối đa 255 byte).\nfail msg_too_long\n".to_string();
            }
            let now = world.frames.load(Ordering::Relaxed);
            let mut accounts = world.accounts.lock().expect("accounts");
            let Some((role_name, faction, my_world, my_x, my_y, last_chat_tick, chat_forbidden)) = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| {
                    (
                        r.name.clone(),
                        r.stats.faction.clone(),
                        r.world,
                        r.x,
                        r.y,
                        r.last_chat_tick,
                        r.stats.chat_forbidden,
                    )
                })
            else {
                return "fail enter first\n".to_string();
            };
            // `KServerCore::PayForSpeech` (`0x0804e920`, check at `0x0804e960`):
            // bit `0x1` at `KPlayer + 0x20394` (`SetChatFlag`) forbids speaking on all channels.
            if chat_forbidden {
                return "msg Bạn đang bị cấm trò chuyện!\nfail chat_forbidden\n".to_string();
            }
            // Only the server can supply item details. Resolve every ID against the
            // sender's current bag or equipment before publishing any message.
            let mut bot_text = clean.clone();
            let linked_payload = if let Some(parts) = linked {
                bot_text.clear();
                let stats = &accounts.get(&name).and_then(|a| a.role.as_ref()).unwrap().stats;
                let mut encoded = Vec::new();
                let mut display_len = 0usize;
                for (text, uid) in parts {
                    display_len += text.len();
                    bot_text.push_str(&text);
                    encoded.push(jx_data::chat_link::hex_encode(&text));
                    if let Some(uid) = uid {
                        let item = stats
                            .bag
                            .iter()
                            .find(|i| i.uid == uid)
                            .map(|i| (i, 0, None))
                            .or_else(|| {
                                stats.equipped.iter().enumerate().find_map(|(slot, i)| {
                                    i.as_ref()
                                        .filter(|i| i.uid == uid)
                                        .map(|i| (i, stats.equip_active_count(slot), Some(slot)))
                                })
                            });
                        let Some((item, active, worn)) = item else {
                            return "msg Vật phẩm không còn thuộc hành trang hoặc trang bị.\nfail invalid_item_link\n"
                                .to_string();
                        };
                        display_len += item.name.len() + 2;
                        bot_text.push_str(&format!("[{}]", item.name));
                        let snapshot =
                            jx_data::chat_link::item_snapshot(&item.protocol_fields(active), worn);
                        encoded.push(jx_data::chat_link::hex_encode(&snapshot));
                    }
                }
                if display_len > MAX_CHAT_LEN_BYTES {
                    return "msg Tin nhắn quá dài (tối đa 255 byte).\nfail msg_too_long\n"
                        .to_string();
                }
                Some(encoded.join("."))
            } else {
                None
            };
            // Only the people of a channel may read it.
            let mut whisper_target_acct: Option<String> = None;
            let team = match channel {
                "team" => {
                    let teams = world.teams.lock().expect("teams");
                    let Some(team) = teams.team_of(&name) else {
                        return "msg Bạn chưa vào tổ đội!\nfail no_team\n".to_string();
                    };
                    team.people()
                }
                "faction" if faction.is_empty() => {
                    return "msg Bạn chưa gia nhập môn phái!\nfail no_faction\n".to_string();
                }
                "whisper" => {
                    let target_name = whisper_target.as_deref().unwrap_or("");
                    if target_name == role_name || crate::social::decode_wire_token(target_name) == role_name {
                        return "msg Không thể gửi mật ngữ cho chính mình!\nfail whisper_self\n".to_string();
                    }
                    if let Some((target_acct, _)) =
                        crate::social::find_online_player_acct(&accounts, target_name, &name)
                    {
                        let blocked = accounts
                            .get(&target_acct)
                            .and_then(|a| a.role.as_ref())
                            .is_some_and(|r| crate::social::blocks_communication(&r.stats.social, &role_name));
                        if blocked {
                            return "msg Đối phương đã đưa bạn vào sổ bìa đen, không thể gửi mật ngữ!\nfail blacklisted\n"
                                .to_string();
                        }
                        whisper_target_acct = Some(target_acct);
                    } else {
                        // Recipient is offline (`game_y_unpacked.exe` `0x45bd10..0x45bd65`):
                        // - Existing offline character (`0x53b854`): queue & deliver on next login.
                        // - Non-existent character (`0x53b80c`): reject without burning cooldown.
                        let on_cooldown = last_chat_tick
                            .is_some_and(|t| now.saturating_sub(t) < CHAT_COOLDOWN_TICKS);
                        let target_disp = crate::social::decode_wire_token(target_name);
                        let not_found_reply = format!(
                            "msg Xin thông cảm, {target_disp} không ở trong VLTK, tin tức không thể chuyển đến!\nfail target_offline\n"
                        );
                        if let Some(goddess) = world.goddess.clone() {
                            // Never hold `accounts` across Goddess TCP I/O.
                            drop(accounts);
                            if on_cooldown {
                                return "msg Bạn gửi tin nhắn quá nhanh, hãy chờ một chút!\nfail chat_cooldown\n"
                                    .to_string();
                            }
                            match goddess.queue_offline_whisper(
                                target_name,
                                &role_name,
                                &bot_text,
                                jx_role::MAX_OFFLINE_WHISPERS,
                            ) {
                                Ok(()) => {
                                    let mut accounts = world.accounts.lock().expect("accounts");
                                    if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                                        me.last_chat_tick = Some(now);
                                    }
                                    let echo = match linked_payload.as_deref() {
                                        Some(payload) => format!("chatlink whisper ->{target_name} {payload}"),
                                        None => format!("chat whisper ->{target_name} {bot_text}"),
                                    };
                                    return format!(
                                        "{echo}\nmsg {target_disp} hiện không có trên mạng, lần sau lên mạng anh ấy (/ cô ấy) mới nhận được tin tức Bạn vừa phát ra.\nok say\n"
                                    );
                                }
                                Err(jx_role::ClientError::Remote { code, .. }) if code == "blacklisted" => {
                                    return "msg Đối phương đã đưa bạn vào sổ bìa đen, không thể gửi mật ngữ!\nfail blacklisted\n"
                                        .to_string();
                                }
                                Err(_) => return not_found_reply,
                            }
                        } else {
                            let mut social_rt = world.social.lock().expect("social");
                            let Some((canonical_target, bl)) = social_rt.resolve_known_role(target_name) else {
                                return not_found_reply;
                            };
                            if bl.iter().any(|b| b == &role_name) {
                                return "msg Đối phương đã đưa bạn vào sổ bìa đen, không thể gửi mật ngữ!\nfail blacklisted\n"
                                    .to_string();
                            }
                            if on_cooldown {
                                return "msg Bạn gửi tin nhắn quá nhanh, hãy chờ một chút!\nfail chat_cooldown\n"
                                    .to_string();
                            }
                            social_rt.queue_offline_whisper(&canonical_target, &role_name, &bot_text);
                            drop(social_rt);
                            if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                                me.last_chat_tick = Some(now);
                            }
                            let echo = match linked_payload.as_deref() {
                                Some(payload) => format!("chatlink whisper ->{target_name} {payload}"),
                                None => format!("chat whisper ->{target_name} {bot_text}"),
                            };
                            return format!(
                                "{echo}\nmsg {target_disp} hiện không có trên mạng, lần sau lên mạng anh ấy (/ cô ấy) mới nhận được tin tức Bạn vừa phát ra.\nok say\n"
                            );
                        }
                    }
                    Vec::new()
                }
                "tong" => {
                    let my_tong = accounts
                        .get(&name)
                        .and_then(|a| a.role.as_ref())
                        .map(|r| r.stats.tong_name.clone())
                        .unwrap_or_default();
                    if my_tong.is_empty() {
                        return "msg Bạn chưa gia nhập bang hội!\nfail no_tong\n".to_string();
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            };
            // World channel uses its own cooldown stored on `World` (`SendMsgInterval=60000` in SHXT 2006)
            // so relogging cannot bypass it.
            if channel == "world" {
                if let Err(remain_secs) = crate::listen::check_world_chat_cooldown(world, &name, now) {
                    return format!(
                        "msg Bạn cần chờ {remain_secs} giây nữa mới có thể gửi kênh thế giới!\nfail world_chat_cooldown {remain_secs}\n"
                    );
                }
            }
            // `KPlayerChat::ServerSendChat` (`0x081df800`): near/team/faction/whisper share a 20-tick counter.
            if matches!(channel, "near" | "team" | "faction" | "whisper" | "tong")
                && last_chat_tick.is_some_and(|t| now.saturating_sub(t) < CHAT_COOLDOWN_TICKS)
            {
                return "msg Bạn gửi tin nhắn quá nhanh, hãy chờ một chút!\nfail chat_cooldown\n".to_string();
            }
            if channel == "world" {
                crate::listen::record_world_chat_tick(world, &name, now);
            } else if matches!(channel, "near" | "team" | "faction" | "whisper" | "tong") {
                if let Some(me) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) {
                    me.last_chat_tick = Some(now);
                }
            }
            if channel == "whisper" {
                let target_name = whisper_target.as_deref().unwrap_or("");
                let (recv_line, echo_line) = match linked_payload {
                    Some(payload) => (
                        format!("chatlink whisper {role_name} {payload}"),
                        format!("chatlink whisper ->{target_name} {payload}"),
                    ),
                    None => (
                        format!("chat whisper {role_name} {clean}"),
                        format!("chat whisper ->{target_name} {clean}"),
                    ),
                };
                if let Some(target_acct) = whisper_target_acct.as_deref() {
                    if let Some(target) = accounts.get_mut(target_acct).and_then(|a| a.role.as_mut()) {
                        if (target.muted_channels & channel_bit) == 0 {
                            target.pending_events.push(recv_line);
                        }
                    }
                }
                return format!("{echo_line}\nok say\n");
            }
            let line = match linked_payload {
                Some(payload) => format!("chatlink {channel} {role_name} {payload}"),
                None => format!("chat {channel} {role_name} {clean}"),
            };
            let my_tong = accounts
                .get(&name)
                .and_then(|a| a.role.as_ref())
                .map(|r| r.stats.tong_name.clone())
                .unwrap_or_default();
            for (acct_name, acct) in accounts.iter_mut() {
                let Some(other) = acct.role.as_mut().filter(|_| acct_name != &name) else { continue };
                if (other.muted_channels & channel_bit) != 0 {
                    continue;
                }
                let reads = match channel {
                    "near" => other.world == my_world && in_sync_region(my_x, my_y, other.x, other.y),
                    "team" => team.contains(acct_name),
                    "faction" => other.stats.faction == faction,
                    "tong" => !my_tong.is_empty() && other.stats.tong_name == my_tong,
                    _ => true,
                };
                if reads {
                    other.pending_events.push(line.clone());
                }
            }
            if matches!(channel, "near" | "world") {
                drop(accounts);
                world.modules.on_chat(world, &name, channel, &bot_text);
            }
            format!("{line}\nok say\n")
        }
        "usepotion" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể dùng thuốc khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(slot) = parts.next().and_then(parse_quick_slot) else {
                return "fail usepotion <1-9>\n".to_string();
            };
            enum UsePotionAction {
                Reply(String),
                MagicScript { uid: u32, script: String },
            }
            let action = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                let Some(q) = role.stats.quick_potions[slot - 1] else {
                    return format!(
                        "msg Ô phím tắt [{slot}] chưa gắn vật phẩm tiêu hao!\nok usepotion 0\n"
                    );
                };
                if q.genre == ITEM_GENRE_TOWNPORTAL {
                    let no_msg = format!(
                        "msg Đã hết Thổ Địa Phù ở phím tắt [{slot}]! Hãy mua thêm ở Tiệm Tạp Hóa.\nok usepotion 0\n"
                    );
                    match try_use_town_portal(
                        world,
                        &name,
                        role,
                        |stats| {
                        let has_unlimited = stats
                            .bag
                            .iter()
                            .any(|i| i.genre == ITEM_GENRE_TOWNPORTAL && i.price == 0);
                        if has_unlimited {
                            true
                        } else {
                            stats.consume_bag_genre(ITEM_GENRE_TOWNPORTAL)
                        }
                    },
                        &no_msg,
                        |_| format!("ok usepotion {slot}\n"),
                    ) {
                        Ok(reply) => UsePotionAction::Reply(reply),
                        Err(err) => return err,
                    }
                } else if q.genre == ITEM_GENRE_MAGIC {
                    let Some(uid) = role
                        .stats
                        .bag
                        .iter()
                        .filter(|i| {
                            i.genre == ITEM_GENRE_MAGIC
                                && i.detail == q.detail
                                && i.particular == q.particular
                                && i.count > 0
                        })
                        .min_by_key(|i| i.count)
                        .map(|i| i.uid)
                    else {
                        return format!(
                            "msg Đã hết vật phẩm ở phím tắt [{slot}]!\nok usepotion 0\n"
                        );
                    };
                    let Some(script) = world
                        .item_catalog
                        .item_script(ITEM_GENRE_MAGIC, q.detail, q.particular)
                        .map(|s| s.to_string())
                    else {
                        return "fail not_consumable\n".to_string();
                    };
                    UsePotionAction::MagicScript { uid, script }
                } else if q.genre == ITEM_GENRE_MEDICINE {
                    let detail = q.detail as u8;
                    if role.stats.potion_count(detail, q.level) <= 0 {
                        return format!(
                            "msg Đã hết thuốc ở phím tắt [{slot}]! Hãy gặp Chủ Tiệm Thuốc trong thành hoặc mở Kỳ Trân Các ở khu phi chiến đấu.\nok usepotion 0\n"
                        );
                    }
                    let Some(tpl) = world.item_catalog.potion(detail, q.level) else {
                        return "fail no_potion\n".to_string();
                    };
                    if !role.stats.consume_potion(detail, q.level) {
                        return "ok usepotion 0\n".to_string();
                    }
                    if let Err(reason) = role.stats.apply_potion_template(tpl) {
                        return format!("fail {reason}\n");
                    }
                    role.stat_dirty = false;
                    let msg = format_potion_use_msg(tpl);
                    UsePotionAction::Reply(format!(
                        "msg {msg}\n{}{}ok usepotion {slot}\n",
                        role.stats.stat_line(&world.player_tables),
                        role.stats.inv_lines()
                    ))
                } else {
                    return "fail not_consumable\n".to_string();
                }
            };
            let reply = match action {
                UsePotionAction::Reply(r) => r,
                UsePotionAction::MagicScript { uid, script } => {
                    match execute_magic_script_item(
                        world,
                        &name,
                        uid,
                        script,
                        &format!("ok usepotion {slot}\n"),
                    ) {
                        Ok(r) => r,
                        Err(err) => return err,
                    }
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "useitem" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể sử dụng vật phẩm khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail useitem <uid>\n".to_string();
            };
            enum UseItemAction {
                Reply(String),
                MagicScript(String),
            }
            let action = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(record) = accounts.get_mut(&name) else {
                    return "fail enter first\n".to_string();
                };
                let active = record.active_session == Some(session_id);
                let Some(role) = record.role.as_mut() else {
                    return "fail enter first\n".to_string();
                };
                if role.stats.is_dead() {
                    return "fail player_dead\n".to_string();
                }
                let Some(idx) = role.stats.bag.iter().position(|i| i.uid == uid) else {
                    return "fail no_item\n".to_string();
                };
                let item = role.stats.bag[idx].clone();
                if let Some(reply) = world.modules.use_item(world, role, &name, &item, active) {
                    return reply;
                }
                let item_genre = role.stats.bag[idx].genre;
                if item_genre == ITEM_GENRE_TOWNPORTAL {
                    match try_use_town_portal(
                        world,
                        &name,
                        role,
                        |stats| {
                            if let Some(pos) = stats.bag.iter().position(|i| i.uid == uid) {
                                // Unlimited bound talisman (price == 0, like Ky Tran Cac) is never consumed.
                                if stats.bag[pos].price != 0 {
                                    if stats.bag[pos].count <= 1 {
                                        stats.bag.remove(pos);
                                    } else {
                                        stats.bag[pos].count -= 1;
                                    }
                                }
                                true
                            } else {
                                false
                            }
                        },
                        "fail no_item\n",
                        |_| format!("ok useitem {uid}\n"),
                    ) {
                        Ok(reply) => UseItemAction::Reply(reply),
                        Err(err) => return err,
                    }
                } else if item_genre == ITEM_GENRE_MEDICINE {
                    let detail = role.stats.bag[idx].detail as u8;
                    let level = role.stats.bag[idx].level;
                    let Some(tpl) = world.item_catalog.potion(detail, level) else {
                        return "fail no_potion\n".to_string();
                    };
                    if let Err(reason) = role.stats.apply_potion_template(tpl) {
                        return format!("fail {reason}\n");
                    }
                    if role.stats.bag[idx].count <= 1 {
                        role.stats.bag.remove(idx);
                    } else {
                        role.stats.bag[idx].count -= 1;
                    }
                    role.stat_dirty = false;
                    let msg = format_potion_use_msg(tpl);
                    UseItemAction::Reply(format!(
                        "msg {msg}\n{}{}ok useitem {uid}\n",
                        role.stats.stat_line(&world.player_tables),
                        role.stats.inv_lines()
                    ))
                } else if item_genre == ITEM_GENRE_MAGIC {
                    let detail = role.stats.bag[idx].detail;
                    let particular = role.stats.bag[idx].particular;
                    let Some(script) = world
                        .item_catalog
                        .item_script(item_genre, detail, particular)
                        .map(|s| s.to_string())
                    else {
                        return "fail not_consumable\n".to_string();
                    };
                    UseItemAction::MagicScript(script)
                } else {
                    return "fail not_consumable\n".to_string();
                }
            };
            let reply = match action {
                UseItemAction::Reply(r) => r,
                UseItemAction::MagicScript(script) => {
                    match execute_magic_script_item(
                        world,
                        &name,
                        uid,
                        script,
                        &format!("ok useitem {uid}\n"),
                    ) {
                        Ok(r) => r,
                        Err(err) => return err,
                    }
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "bindpotion" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể thay đổi ô nhanh khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(slot) = parts.next().and_then(parse_quick_slot) else {
                return "fail bindpotion <1-9> <detail> <level> [genre] [particular]\n".to_string();
            };
            let Some(detail) = parts.next().and_then(|v| v.parse::<u16>().ok()) else {
                return "fail bindpotion <1-9> <detail> <level> [genre] [particular]\n".to_string();
            };
            let Some(level) = parts.next().and_then(|v| v.parse::<i32>().ok()) else {
                return "fail bindpotion <1-9> <detail> <level> [genre] [particular]\n".to_string();
            };
            let genre = parts
                .next()
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(ITEM_GENRE_MEDICINE);
            let particular = parts.next().and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
            let bind_name = match world
                .item_catalog
                .validate_quickbar_item(genre, detail, particular, level)
            {
                Ok(n) => n,
                Err("quickbar_size") => {
                    return "msg Chỉ vật phẩm kích thước 1×1 mới có thể đặt vào ô nhanh!\nfail quickbar_size\n"
                        .to_string();
                }
                Err("not_quickbar") => {
                    return "msg Vật phẩm này không thể đặt vào ô nhanh!\nfail not_quickbar\n"
                        .to_string();
                }
                Err(err) => return format!("fail {err}\n"),
            };
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if role
                    .stats
                    .has_duplicate_quick_gdp(slot - 1, genre, detail, particular)
                {
                    return "msg Vật phẩm cùng loại đã nằm ở một ô nhanh khác!\nfail duplicate_quick_slot\n"
                        .to_string();
                }
                role.stats.quick_potions[slot - 1] = Some(QuickPotionRef {
                    genre,
                    detail,
                    particular,
                    level,
                });
                role.stat_dirty = false;
                format!(
                    "msg Đã gắn [{bind_name}] vào phím tắt [{slot}].\n{}ok bindpotion {slot}\n",
                    role.stats.stat_line(&world.player_tables)
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
        "swapqpot" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể thay đổi ô nhanh khi đang giao dịch!\nfail trading\n".to_string();
            }
            let (Some(src), Some(dst)) = (
                parts.next().and_then(parse_quick_slot),
                parts.next().and_then(parse_quick_slot),
            ) else {
                return "fail swapqpot <1-9> <1-9>\n".to_string();
            };
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if src != dst {
                    role.stats.quick_potions.swap(src - 1, dst - 1);
                }
                role.stat_dirty = false;
                format!(
                    "{}ok swapqpot {src} {dst}\n",
                    role.stats.stat_line(&world.player_tables)
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
        "clearqpot" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Không thể thay đổi ô nhanh khi đang giao dịch!\nfail trading\n".to_string();
            }
            let Some(slot) = parts.next().and_then(parse_quick_slot) else {
                return "fail clearqpot <1-9>\n".to_string();
            };
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                role.stats.quick_potions[slot - 1] = None;
                role.stat_dirty = false;
                format!(
                    "{}ok clearqpot {slot}\n",
                    role.stats.stat_line(&world.player_tables)
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
        "sell" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Đang giao dịch, không thể bán vật phẩm!\nfail trading\n".to_string();
            }
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail sell <uid> [qty]\n".to_string();
            };
            let requested_qty = match parts.next() {
                None => None,
                Some(raw) if !raw.is_empty() && raw.bytes().all(|c| c.is_ascii_digit()) => {
                    match raw.parse::<u16>() {
                        Ok(q) if q > 0 => Some(q),
                        _ => return "fail sell <uid> [qty]\n".to_string(),
                    }
                }
                Some(_) => return "fail sell <uid> [qty]\n".to_string(),
            };
            if parts.next().is_some() {
                return "fail sell <uid> [qty]\n".to_string();
            }
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.can_buy_shop() {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                    if role.stats.fight_state != 0 {
                        role.open_ktc = false;
                    }
                    return "msg Hãy mở cửa hàng NPC trong thành để bán vật phẩm!\nfail need_npc\n".to_string();
                }
                let Some(idx) = role.stats.bag.iter().position(|i| i.uid == uid) else {
                    return "msg Vật phẩm không còn trong hành trang.\nok sell fail\n".to_string();
                };
                world.item_catalog.stamp_forbit_sell(&mut role.stats.bag[idx]);
                if world.modules.is_bound(&role.stats.bag[idx]) {
                    return "msg Vật phẩm cố định không thể bán!\nok sell fail\n".to_string();
                }
                if role.stats.bag[idx].genre == crate::item::ITEM_GENRE_QUEST {
                    return "msg Vật phẩm nhiệm vụ không thể bán!\nok sell fail\n".to_string();
                }
                if !role.stats.bag[idx].is_sellable() {
                    return "msg Vật phẩm này không thể bán!\nok sell fail\n".to_string();
                }
                let available = role.stats.bag[idx].count.max(1);
                let sell_qty = match requested_qty {
                    None => available,
                    Some(q) if q <= available => q,
                    Some(_) => {
                        return "msg Số lượng bán không hợp lệ!\nfail bad_qty\n".to_string();
                    }
                };
                let gain = role.stats.bag[idx].sell_price_for_qty(sell_qty);
                let Some(next_cash) = crate::item::checked_add_cash(role.stats.cash, gain) else {
                    return "msg Ngân lượng mang theo đã đầy!\nfail cash_overflow\n".to_string();
                };
                let iname = if sell_qty == available {
                    role.stats.bag.remove(idx).name
                } else {
                    let item = &mut role.stats.bag[idx];
                    item.count = available - sell_qty;
                    item.name.clone()
                };
                role.stats.cash = next_cash;
                role.stat_dirty = false;
                if sell_qty > 1 {
                    format!(
                        "msg Đã bán x{sell_qty} [{iname}] (+{gain} lượng).\n{}{}ok sell {uid}\n",
                        role.stats.stat_line(&world.player_tables),
                        role.stats.inv_lines()
                    )
                } else {
                    format!(
                        "msg Đã bán [{iname}] (+{gain} lượng).\n{}{}ok sell {uid}\n",
                        role.stats.stat_line(&world.player_tables),
                        role.stats.inv_lines()
                    )
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "repair" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            let Some(uid) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
                return "fail repair <uid>\n".to_string();
            };
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.can_buy_shop() {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                    if role.stats.fight_state != 0 {
                        role.open_ktc = false;
                    }
                    return "msg Hãy mở cửa hàng NPC trong thành để sửa trang bị!\nfail need_npc\n".to_string();
                }
                let worn_idx = role
                    .stats
                    .equipped
                    .iter()
                    .position(|s| s.as_ref().is_some_and(|i| i.uid == uid));
                let bag_idx = if worn_idx.is_none() {
                    role.stats.bag.iter().position(|i| i.uid == uid)
                } else {
                    None
                };
                let (can_repair, cost, iname) = if let Some(s) = worn_idx {
                    let it = role.stats.equipped[s].as_ref().unwrap();
                    (
                        it.can_be_repaired(),
                        it.repair_price(world.repair_params),
                        it.name.clone(),
                    )
                } else if let Some(bi) = bag_idx {
                    let it = &role.stats.bag[bi];
                    (
                        it.can_be_repaired(),
                        it.repair_price(world.repair_params),
                        it.name.clone(),
                    )
                } else {
                    return "msg Không tìm thấy trang bị cần sửa.\nok repair fail\n".to_string();
                };
                if !can_repair || cost == 0 {
                    return "msg Trang bị này không thể sửa hoặc độ bền đang đầy!\nok repair fail\n".to_string();
                }
                if role.stats.cash < cost {
                    return format!(
                        "msg Không đủ ngân lượng để sửa [{iname}] (cần {cost} lượng)!\nok repair fail\n"
                    );
                }
                role.stats.cash -= cost;
                if let Some(s) = worn_idx {
                    let it = role.stats.equipped[s].as_mut().unwrap();
                    it.durability = it.max_durability.min(0xffff);
                    role.stats.recalc_equip_bonuses(&world.player_tables);
                } else if let Some(bi) = bag_idx {
                    let it = &mut role.stats.bag[bi];
                    it.durability = it.max_durability.min(0xffff);
                }
                role.stat_dirty = false;
                format!(
                    "msg Đã sửa [{iname}] (-{cost} lượng).\n{}{}ok repair {uid} {cost}\n",
                    role.stats.stat_line(&world.player_tables),
                    role.stats.inv_lines()
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
        "sell_white" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Đang giao dịch, không thể bán vật phẩm!\nfail trading\n".to_string();
            }
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.can_buy_shop() {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                    if role.stats.fight_state != 0 {
                        role.open_ktc = false;
                    }
                    return "msg Hãy mở cửa hàng NPC trong thành để bán vật phẩm!\nfail need_npc\n".to_string();
                }
                let mut sold_count = 0usize;
                let mut total_gain = 0i32;
                let mut cash_cursor = role.stats.cash;
                let mut overflow = false;
                for it in &mut role.stats.bag {
                    world.item_catalog.stamp_forbit_sell(it);
                }
                role.stats.bag.retain(|it| {
                    if it.genre == crate::item::ITEM_GENRE_EQUIP
                        && it.quality == 0
                        && it.is_sellable()
                        && !world.modules.is_bound(it)
                    {
                        let gain = it.sell_price();
                        if let Some(next) = crate::item::checked_add_cash(cash_cursor, gain) {
                            cash_cursor = next;
                            total_gain = total_gain.saturating_add(gain);
                            sold_count += 1;
                            false
                        } else {
                            overflow = true;
                            true
                        }
                    } else {
                        true
                    }
                });
                if overflow && sold_count == 0 {
                    return "msg Ngân lượng mang theo đã đầy!\nfail cash_overflow\n".to_string();
                }
                if sold_count == 0 {
                    return "msg Không có trang bị trắng nào trong hành trang để bán.\nok sell_white 0\n".to_string();
                }
                role.stats.cash = cash_cursor;
                role.stat_dirty = false;
                format!(
                    "msg Đã bán {sold_count} trang bị trắng (+{total_gain} lượng).\n{}{}ok sell_white {sold_count}\n",
                    role.stats.stat_line(&world.player_tables),
                    role.stats.inv_lines()
                )
            };
            save_account_snapshot(world, &name);
            reply
        }
                "buy" => {
            let Some(name) = account.clone() else {
                return "fail login first\n".to_string();
            };
            if world.modules.is_busy(&name) {
                return "msg Đang giao dịch, không thể mua vật phẩm!\nfail trading\n".to_string();
            }
            let Some(item_key) = parts.next() else {
                return "fail buy <item>\n".to_string();
            };
            let req_qty = parts
                .next()
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(1)
                .clamp(1, 20);
            let reply = {
                let mut accounts = world.accounts.lock().expect("accounts");
                let Some(role) = accounts.get_mut(&name).and_then(|a| a.role.as_mut()) else {
                    return "fail enter first\n".to_string();
                };
                if !role.can_buy_shop() {
                    role.open_shop_at = None;
                    role.open_shop_id = 0;
                    if role.stats.fight_state != 0 {
                        role.open_ktc = false;
                    }
                    return "msg Hãy đến gặp NPC Tạp Hóa / Tiệm Thuốc / Thợ Rèn hoặc mở Kỳ Trân Các trong khu phi chiến đấu để mua hàng!\nfail need_npc\n".to_string();
                }
                // `KBuySell::Buy` (`0x081fe950`): only sell goods listed in the currently open shop.
                let Some(goods_id) = item_key.strip_prefix("good_").and_then(|s| s.parse::<usize>().ok()) else {
                    return "msg Mặt hàng không tồn tại.\nok buy fail\n".to_string();
                };
                {
                    let active_shop_id = if role.open_ktc && role.stats.fight_state == 0 {
                        0
                    } else if role.is_near_open_shop() {
                        role.open_shop_id
                    } else {
                        -1
                    };
                    if active_shop_id < 0 || !world.item_catalog.shop_contains(active_shop_id, goods_id) {
                        return "msg Cửa hàng này không bán vật phẩm này!\nok buy fail\n".to_string();
                    }
                    let Some(spec) = world.item_catalog.good_spec(goods_id).copied() else {
                        return "msg Mặt hàng không tồn tại.\nok buy fail\n".to_string();
                    };
                    if spec.genre == ITEM_GENRE_MEDICINE {
                        let Some(tpl) = world.item_catalog.potion(spec.detail as u8, spec.level) else {
                            return "msg Mặt hàng không tồn tại.\nok buy fail\n".to_string();
                        };
                        let unit_price = crate::item::ItemCatalog::resolve_good_price(&spec, tpl.price);
                        let total_cost = unit_price.saturating_mul(req_qty as i32);
                        if role.stats.cash < total_cost {
                            return format!(
                                "msg Không đủ {total_cost} lượng bạc để mua x{req_qty} [{}]!\nok buy fail\n",
                                tpl.name
                            );
                        }
                        match role.stats.add_potion(
                            &world.item_catalog,
                            spec.detail as u8,
                            spec.level,
                            req_qty,
                            &mut || world.next_uid.fetch_add(1, Ordering::Relaxed),
                        ) {
                            Ok(t) => {
                                role.stats.cash -= total_cost;
                                role.stat_dirty = false;
                                let mut out = format!(
                                    "msg Đã mua x{req_qty} [{}] (-{total_cost} lượng).\n{}{}",
                                    t.name,
                                    role.stats.stat_line(&world.player_tables),
                                    role.stats.inv_lines()
                                );
                                push_quest_lines_and_hash(world, role, &mut out);
                                out.push_str(&format!("ok buy {item_key}\n"));
                                out
                            }
                            Err("bag_full") => {
                                return "msg Hành trang đã đầy! Hãy dùng hoặc vứt bớt đồ trước khi mua.\nok buy fail\n".to_string();
                            }
                            Err(_) => {
                                return "msg Mặt hàng không tồn tại.\nok buy fail\n".to_string();
                            }
                        }
                    } else {
                        let buy_count: u16 = if spec.genre == crate::item::ITEM_GENRE_EQUIP {
                            1
                        } else {
                            req_qty
                        };
                        let probe_uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                        let Some((first_item, unit_price)) = world.item_catalog.make_good_instance(goods_id, probe_uid) else {
                            return "msg Mặt hàng không tồn tại.\nok buy fail\n".to_string();
                        };
                        let iname = first_item.name.clone();
                        let total_cost = unit_price.saturating_mul(buy_count as i32);
                        if role.stats.cash < total_cost {
                            return format!(
                                "msg Không đủ {total_cost} lượng bạc để mua x{buy_count} [{iname}]!\nok buy fail\n"
                            );
                        }
                        if role.stats.add_to_bag(first_item).is_err() {
                            return "msg Hành trang không đủ chỗ trống!\nfail bag_full\n".to_string();
                        }
                        let mut bought: u16 = 1;
                        while bought < buy_count {
                            let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
                            let Some((next_item, _)) = world.item_catalog.make_good_instance(goods_id, uid) else {
                                break;
                            };
                            if role.stats.add_to_bag(next_item).is_err() {
                                break;
                            }
                            bought += 1;
                        }
                        let spent = unit_price.saturating_mul(bought as i32);
                        role.stats.cash -= spent;
                        role.stat_dirty = false;
                        let mut out = if bought > 1 {
                            format!(
                                "msg Đã mua x{bought} [{iname}] (-{spent} lượng).\n{}{}",
                                role.stats.stat_line(&world.player_tables),
                                role.stats.inv_lines()
                            )
                        } else {
                            format!(
                                "msg Đã mua [{iname}] (-{spent} lượng).\n{}{}",
                                role.stats.stat_line(&world.player_tables),
                                role.stats.inv_lines()
                            )
                        };
                        push_quest_lines_and_hash(world, role, &mut out);
                        if role.stats.tasks.get(&1028).copied() == Some(1) {
                            emit_datau_lines(
                                role,
                                false,
                                &world.modules,
                                Some(&world.root),
                                &world.player_tables,
                                &world.item_catalog,
                                &mut out,
                            );
                        }
                        out.push_str(&format!("ok buy {item_key}\n"));
                        out
                    }
                }
            };
            save_account_snapshot(world, &name);
            reply
        }
        "quit" => "bye\n".to_string(),
        _ => world.modules.command(world, verb, account.as_deref(), session_id, &parts.collect::<Vec<_>>()),
    }
}

