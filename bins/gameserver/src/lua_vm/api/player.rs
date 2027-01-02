use super::*;

fn normalize_faction_id(raw: &str) -> &str {
    match raw.trim() {
        "少林派" | "shaolin" => "shaolin",
        "天王帮" | "tianwang" => "tianwang",
        "唐门" | "tangmen" => "tangmen",
        "五毒教" | "wudu" => "wudu",
        "峨嵋派" | "emei" => "emei",
        "翠烟门" | "cuiyan" => "cuiyan",
        "丐帮" | "gaibang" => "gaibang",
        "天忍教" | "tianren" => "tianren",
        "武当派" | "wudang" => "wudang",
        "昆仑派" | "kunlun" => "kunlun",
        other => other,
    }
}

lua_cb!(cb_get_faction, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        push_str(lib, l, "");
        return 1;
    };
    let fac = normalize_faction_id(&p.stats.faction);
    push_str(lib, l, fac);
    1
});

lua_cb!(cb_get_account, |ctx, lib, l| {
    if ctx.cur_player(l).is_none() {
        push_str(lib, l, "");
        return 1;
    }
    push_str(lib, l, "player");
    1
});

lua_cb!(cb_set_faction, |ctx, lib, l| {
    // Mirrors `LuaChangePlayerFaction` (`0x0812a860`):
    // 1. Always calls `LeaveCurFaction` (`0x080c3050`): clears current faction, sets camp = 4.
    // 2. Empty name returns 1.
    // 3. Otherwise calls `AddFaction(series, name)` (`0x080c3130` / `0x080d9b40` / `0x080d9a10`):
    //    on success sets faction, last_faction, camp (and cur_camp), returns 1;
    //    on failure returns 0 (leaving current faction cleared and camp = 4).
    let name = read_str(lib, l, 1).unwrap_or_default();
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.view.stats.faction.clear();
    slot.view.stats.camp = 4;
    slot.view.stats.cur_camp = 4;
    if name.is_empty() {
        (lib.pushinteger)(l, 1);
        return 1;
    }
    let fid = crate::player::faction_id(&name);
    if fid >= 0 && crate::player::faction_matches_series(slot.view.stats.series, fid) {
        let norm = normalize_faction_id(&name).to_string();
        let camp = crate::player::faction_camp(&norm);
        slot.view.stats.faction = norm;
        slot.view.stats.last_faction = fid;
        slot.view.stats.camp = camp;
        slot.view.stats.cur_camp = camp;
        (lib.pushinteger)(l, 1);
    } else {
        (lib.pushinteger)(l, 0);
    }
    1
});

lua_cb!(cb_get_series, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.series as i64);
    1
});

// `LuaGetLevel` (`0x08124430`): returns 0 values (`nil`) when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_get_level, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        return 0;
    };
    (lib.pushinteger)(l, p.stats.level as i64);
    1
});

// `LuaGetTeamSize` (`0x08127460`): returns 0 when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_get_team_size, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.team.size());
    1
});

lua_cb!(cb_is_captain, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let v = p.team.id != 0 && p.team.is_leader;
    (lib.pushinteger)(l, i64::from(v));
    1
});

lua_cb!(cb_get_team, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.team.id as i64);
    1
});

// `LuaGetTeamMemberId` (`0x08127510`): pushes `-1` when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_get_team_member, |ctx, lib, l| {
    let n = (lib.tointegerx)(l, 1, ptr::null_mut());
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, -1);
        return 1;
    };
    (lib.pushinteger)(l, p.team.member(n));
    1
});

// LeaveTeam(): leave now in the view (camp restored, R7); the caller applies it to the party.
lua_cb!(cb_leave_team, |ctx, _lib, l| {
    let Some(slot) = ctx.cur_slot_mut(l) else {
        return 0;
    };
    if slot.view.team.id != 0 {
        slot.view.team = ScriptTeamView::default();
        slot.view.stats.cur_camp = slot.view.stats.camp;
        slot.outcome.leave_team = true;
    }
    0
});

lua_cb!(cb_add_repute, |ctx, lib, l| {
    let amount = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.add_repute(amount);
    }
    0
});

lua_cb!(cb_get_repute, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.repute() as i64);
    1
});

lua_cb!(cb_get_lead_level, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.lead_level as i64);
    1
});

lua_cb!(cb_get_sex, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.sex as i64);
    1
});

// `PARTNER_GetCurPartner()`: `(partnerIndex, partnerState)`.
// Index `< 1` or state `0` means no companion is summoned. This server has no
// partner runtime yet, so the original "no current partner" result is returned.
lua_cb!(cb_partner_get_cur_partner, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    (lib.pushinteger)(l, 0);
    2
});

lua_cb!(cb_partner_get_setting_idx, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    1
});

lua_cb!(cb_partner_get_name, |_ctx, lib, l| {
    push_str(lib, l, "");
    1
});

lua_cb!(cb_get_last_diag_npc, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    1
});

lua_cb!(cb_get_npc_setting_idx, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    1
});

lua_cb!(cb_get_npc_name, |_ctx, lib, l| {
    push_str(lib, l, "");
    1
});

lua_cb!(cb_push_string, |ctx, lib, l| {
    ctx.str_stack.push(read_str(lib, l, 1).unwrap_or_default());
    0
});

lua_cb!(cb_append_string, |ctx, lib, l| {
    let extra = read_str(lib, l, 1).unwrap_or_default();
    if let Some(top) = ctx.str_stack.last_mut() {
        top.push_str(&extra);
    } else {
        ctx.str_stack.push(extra);
    }
    0
});

lua_cb!(cb_replace_string, |ctx, lib, l| {
    let pattern = read_str(lib, l, 1).unwrap_or_default();
    let repl = read_str(lib, l, 2).unwrap_or_default();
    if pattern.is_empty() {
        return 0;
    }
    if let Some(top) = ctx.str_stack.last_mut() {
        *top = top.replace(&pattern, &repl);
    }
    0
});

lua_cb!(cb_pop_string, |ctx, lib, l| {
    let s = ctx.str_stack.pop().unwrap_or_default();
    push_str(lib, l, &s);
    1
});

lua_cb!(cb_get_camp, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.camp as i64);
    1
});

lua_cb!(cb_get_cur_camp, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.cur_camp as i64);
    1
});

lua_cb!(cb_set_camp, |ctx, lib, l| {
    let v = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.camp = v;
    }
    0
});

lua_cb!(cb_set_cur_camp, |ctx, lib, l| {
    let v = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.cur_camp = v;
    }
    0
});

lua_cb!(cb_get_rank, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.rank as i64);
    1
});

lua_cb!(cb_set_rank, |ctx, lib, l| {
    let v = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.rank = v;
    }
    0
});

lua_cb!(cb_get_magic_point, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.skill_points as i64);
    1
});

lua_cb!(cb_add_own_exp, |ctx, lib, l| {
    let amt = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let tables = ctx.tables;
    if amt > 0 {
        if let Some(slot) = ctx.cur_slot_mut(l) {
            slot.view.stats.add_exp(amt, tables);
        }
    }
    0
});

// Deliver a script message to the current player's party.
lua_cb!(cb_msg2team, |ctx, lib, l| {
    let Some(msg) = read_str(lib, l, 1).filter(|s| !s.trim().is_empty()) else { return 0 };
    let Some(player) = ctx.cur_player(l) else { return 0 };
    let members = if player.team.id == 0 { Vec::new() } else { player.team.members.clone() };
    for id in members {
        if let Some(slot) = ctx.players.get_mut(&id) {
            slot.outcome.messages.push(msg.clone());
            slot.dirty = true;
        }
    }
    0
});

lua_cb!(cb_msg2faction, |ctx, lib, l| {
    let top = (lib.gettop)(l);
    let idx = if top >= 2 { 2 } else { 1 };
    if let Some(msg) = read_str(lib, l, idx) {
        if !msg.trim().is_empty() {
            if let Some(slot) = ctx.cur_slot_mut(l) {
                slot.outcome.messages.push(msg);
            }
        }
    }
    0
});

// `LuaGetTaskValue` (`0x0813aaf0`): pushes `nil` when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_get_task, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushnil)(l);
        return 1;
    };
    let id = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let val = p.stats.tasks.get(&id).copied().unwrap_or(0);
    (lib.pushinteger)(l, val as i64);
    1
});

// `LuaSetTaskValue` (`0x08127fb0`): no-op when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_set_task, |ctx, lib, l| {
    let id = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let val = (lib.tointegerx)(l, 2, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.tasks.insert(id, val);
    }
    0
});

// `LuaGetTempTaskValue` (`0x081303f0`): reads `lua_tonumber(L, lua_gettop(L))` (last arg).
// Needed because `月老.lua` calls `OtherPlayer(His_ID, GetTaskTemp, 0, 5)` -> `GetTaskTemp(0, 5)`.
lua_cb!(cb_get_task_temp, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let top = (lib.gettop)(l);
    let id = if top >= 1 {
        (lib.tointegerx)(l, top, ptr::null_mut()) as i32
    } else {
        -1
    };
    let val = if (0..=255).contains(&id) {
        p.stats.task_temps.get(&id).copied().unwrap_or(0)
    } else {
        0
    };
    (lib.pushinteger)(l, val as i64);
    1
});

lua_cb!(cb_set_task_temp, |ctx, lib, l| {
    let id = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let val = (lib.tointegerx)(l, 2, ptr::null_mut()) as i32;
    if (0..=255).contains(&id) {
        if let Some(slot) = ctx.cur_slot_mut(l) {
            slot.view.stats.task_temps.insert(id, val);
        }
    }
    0
});

// `LuaGetPlayerMateName` (`0x08123860`): returns `m_szMateName` ("" when PlayerIndex invalid).
lua_cb!(cb_get_mate_name, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        push_str(lib, l, "");
        return 1;
    };
    push_str(lib, l, &p.stats.mate_name);
    1
});

// `LuaSearchPlayer` (`0x08119430`): returns online player's `PlayerIndex` matching role name, or 0.
lua_cb!(cb_search_player, |ctx, lib, l| {
    if (lib.gettop)(l) < 1 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let Some(target) = read_str(lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let found = ctx
        .players
        .iter()
        .find(|(_, slot)| slot.view.name == target)
        .map(|(&pid, _)| pid as i64)
        .unwrap_or(0);
    (lib.pushinteger)(l, found);
    1
});

/// Finds the `(captain_pid, member_pid)` pair for a 2-member party whose members are both online.
fn find_two_member_team(ctx: &ScriptCtx, team_id: i64) -> Option<(u32, u32)> {
    if team_id <= 0 {
        return None;
    }
    let team_id = team_id as u32;
    let (cap_pid, mem_pid) = ctx.players.values().find_map(|slot| {
        if slot.view.team.id == team_id && slot.view.team.members.len() == 2 {
            Some((slot.view.team.members[0], slot.view.team.members[1]))
        } else {
            None
        }
    })?;
    if cap_pid == mem_pid
        || !ctx.players.contains_key(&cap_pid)
        || !ctx.players.contains_key(&mem_pid)
    {
        return None;
    }
    Some((cap_pid, mem_pid))
}

// `LuaSwearBrother` (0x08142690): validate the entire party before making any changes.
lua_cb!(cb_swear_brother, |ctx, lib, l| {
    let team_id = (lib.tointegerx)(l, 1, ptr::null_mut());
    let mut members = ctx.players.values()
        .find(|slot| team_id > 0 && i64::from(slot.view.team.id) == team_id && slot.view.team.members.len() >= 2)
        .map(|slot| slot.view.team.members.clone())
        .unwrap_or_default();
    members.sort_unstable();
    members.dedup();
    let valid = members.len() >= 2
        && members.contains(&ctx.caller_pid)
        && members.iter().all(|id| ctx.players.get(id).is_some_and(|s| i64::from(s.view.team.id) == team_id));
    if !valid {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let names: Vec<_> = members.iter().map(|id| (*id, ctx.players[id].view.name.clone())).collect();
    let married = members.iter().any(|id| {
        let mate = &ctx.players[id].view.stats.mate_name;
        !mate.is_empty() && names.iter().any(|(other, name)| other != id && name == mate)
    });
    let full = members.iter().any(|id| {
        let social = &ctx.players[id].view.stats.social;
        let missing = names.iter().filter(|(other, name)| other != id && !social.brothers.contains(name)).count();
        social.brothers.len() + missing > crate::social::MAX_SOCIAL_ENTRIES
    });
    if married || full {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    for (id, _) in &names {
        let slot = ctx.players.get_mut(id).unwrap();
        for (other, name) in &names {
            if other != id && !slot.view.stats.social.brothers.contains(name) {
                crate::social::remove_enemy(&mut slot.view.stats.social, name);
                slot.view.stats.social.brothers.push(name.clone());
                slot.outcome.brothers_added.push(name.clone());
                slot.dirty = true;
            }
        }
    }
    (lib.pushinteger)(l, 1);
    1
});

// `LuaMakeEnemy` (0x081153e0) returns 0 without modifying relations.
lua_cb!(cb_lua_make_enemy, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    1
});

// `LuaDoMarry` (`0x0811bf30`): takes `team_id`; requires exactly 2 online members (captain + 1),
// sets each player's `SetMateName` to the other's name (`KPlayerChat::MakeMate` `0x081dea60`).
lua_cb!(cb_do_marry, |ctx, lib, l| {
    if (lib.gettop)(l) < 1 {
        return 0;
    }
    let Some((cap_pid, mem_pid)) = find_two_member_team(ctx, (lib.tointegerx)(l, 1, ptr::null_mut())) else {
        return 0;
    };
    let cap_name = ctx.players[&cap_pid].view.name.clone();
    let mem_name = ctx.players[&mem_pid].view.name.clone();
    if let Some(cap) = ctx.players.get_mut(&cap_pid) {
        crate::social::remove_enemy(&mut cap.view.stats.social, &mem_name);
        cap.view.stats.set_mate_name(&mem_name);
        cap.dirty = true;
    }
    if let Some(mem) = ctx.players.get_mut(&mem_pid) {
        crate::social::remove_enemy(&mut mem.view.stats.social, &cap_name);
        mem.view.stats.set_mate_name(&cap_name);
        mem.dirty = true;
    }
    ctx.caller_slot_mut()
        .outcome
        .married_pairs
        .push((cap_name, mem_name));
    0
});

// `LuaDoMarryDismiss` (`0x081232e0`):
// - 0 args (`UnMarry()`): unilateral divorce (`DismissMate(self_name, mate_name)`).
// - 1+ args (`UnMarry(team_id)`): consensual divorce; requires 2-member team with captain married to member.
lua_cb!(cb_un_marry, |ctx, lib, l| {
    let Some(cur_pid) = ctx.current_player_id(l) else {
        return 0;
    };
    let top = (lib.gettop)(l);
    if top == 0 {
        let (my_name, old_mate) = {
            let slot = &ctx.players[&cur_pid];
            (slot.view.name.clone(), slot.view.stats.mate_name.clone())
        };
        if old_mate.is_empty() {
            return 0;
        }
        if let Some(slot) = ctx.players.get_mut(&cur_pid) {
            slot.view.stats.mate_name.clear();
            slot.dirty = true;
        }
        let online_mate_pid = ctx
            .players
            .iter()
            .find(|(&pid, slot)| pid != cur_pid && slot.view.name == old_mate)
            .map(|(&pid, _)| pid);
        if let Some(mate_pid) = online_mate_pid {
            if let Some(mate) = ctx.players.get_mut(&mate_pid) {
                mate.view.stats.mate_name.clear();
                mate.dirty = true;
            }
        } else {
            ctx.caller_slot_mut()
                .outcome
                .dismissed_offline_mates
                .push((my_name, old_mate));
        }
        return 0;
    }

    let Some((cap_pid, mem_pid)) = find_two_member_team(ctx, (lib.tointegerx)(l, 1, ptr::null_mut())) else {
        return 0;
    };
    let cap_mate = ctx.players[&cap_pid].view.stats.mate_name.clone();
    let mem_name = ctx.players[&mem_pid].view.name.clone();
    if cap_mate != mem_name || mem_name.is_empty() {
        return 0;
    }
    if let Some(cap) = ctx.players.get_mut(&cap_pid) {
        cap.view.stats.mate_name.clear();
        cap.dirty = true;
    }
    if let Some(mem) = ctx.players.get_mut(&mem_pid) {
        mem.view.stats.mate_name.clear();
        mem.dirty = true;
    }
    0
});

// `LuaGetCurServerTime` (`0x0811ade0`): current Unix timestamp in seconds (`time(NULL)`).
lua_cb!(cb_get_cur_server_time, |_ctx, lib, l| {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (lib.pushinteger)(l, secs);
    1
});

// `LuaGetPlayerCashMoney` (`0x081246c0`): returns 0 when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_get_cash, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.cash as i64);
    1
});

// `LuaPlayerPayMoney` (`0x08129140`): returns 0 and leaves everyone untouched when invalid.
lua_cb!(cb_pay, |ctx, lib, l| {
    let amt = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    if amt >= 0 && slot.view.stats.cash >= amt {
        slot.view.stats.cash -= amt;
        (lib.pushinteger)(l, 1);
    } else {
        (lib.pushinteger)(l, 0);
    }
    1
});

// `LuaPlayerEarnMoney` (`0x081290d0`): no-op when `GetPlayerIndex(L) <= 0`.
lua_cb!(cb_earn, |ctx, lib, l| {
    let amt = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if amt > 0 {
        if let Some(slot) = ctx.cur_slot_mut(l) {
            slot.view.stats.cash = slot.view.stats.cash.saturating_add(amt);
        }
    }
    0
});

fn resolve_skill_arg(ctx: &ScriptCtx<'_>, l: *mut c_void, idx: c_int) -> Option<u16> {
    unsafe {
        if (ctx.lib.lua_type)(l, idx) == LUA_TNUMBER {
            let id = (ctx.lib.tointegerx)(l, idx, ptr::null_mut());
            (1..=u16::MAX as i64).contains(&id).then_some(id as u16)
        } else {
            let name = read_str(ctx.lib, l, idx)?;
            ctx.tables.skill_id_by_name(&name)
        }
    }
}

lua_cb!(cb_add_magic, |ctx, lib, l| {
    let top = (lib.gettop)(l);
    if top < 1 {
        return 0;
    }
    let Some(skill_id) = resolve_skill_arg(ctx, l, 1) else {
        return 0;
    };
    let level = if top >= 2 {
        (lib.tointegerx)(l, 2, ptr::null_mut()) as i32
    } else {
        0
    };
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.learn_magic(skill_id, level);
        slot.outcome.skills_changed = true;
    }
    0
});

lua_cb!(cb_del_magic, |ctx, _lib, l| {
    if let Some(skill_id) = resolve_skill_arg(ctx, l, 1) {
        if let Some(slot) = ctx.cur_slot_mut(l) {
            slot.view.stats.del_magic(skill_id);
            slot.outcome.skills_changed = true;
        }
    }
    0
});

lua_cb!(cb_have_magic, |ctx, lib, l| {
    let skill_id = resolve_skill_arg(ctx, l, 1);
    let lv = ctx
        .cur_player(l)
        .and_then(|p| skill_id.map(|sid| p.stats.have_magic(sid)))
        .unwrap_or(-1);
    (lib.pushinteger)(l, lv as i64);
    1
});

lua_cb!(cb_add_magic_point, |ctx, lib, l| {
    let pts = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.skill_points = slot.view.stats.skill_points.saturating_add(pts).max(0);
    }
    0
});

lua_cb!(cb_rollback_skill, |ctx, lib, l| {
    // Mirrors `LuaRollBackSkills` (`0x0812bff0`) -> `KSkillList::ClearSkillLevel` (`0x080fdbc0`):
    // resets learned skills to level 0 EXCEPT `IsWeaponSkill()` (`vptr[0x14]`) and
    // `IsExpSkill()` (`vptr[0x9]`, e.g. 9x skills), preserving learned entries & 9x exp.
    let tables = ctx.tables;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let refunded = slot.view.stats.reset_skill_levels(tables);
    slot.outcome.skills_changed = true;
    (lib.pushinteger)(l, refunded as i64);
    1
});

lua_cb!(cb_clear_magic_point, |ctx, _lib, l| {
    let tables = ctx.tables;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        return 0;
    };
    let mut refunded: i32 = 0;
    for s in &mut slot.view.stats.skills {
        let skip = matches!(s.id, 1 | 2 | 53 | 210 | 400)
            || tables
                .skill_def(s.id)
                .is_some_and(|d| d.weapon_skill || d.is_exp_skill);
        if !skip {
            refunded = refunded.saturating_add(s.level.max(0));
            s.level = 0;
        }
    }
    slot.view.stats.skill_points = slot.view.stats.skill_points.saturating_add(refunded).max(0);
    slot.outcome.skills_changed = true;
    0
});

lua_cb!(cb_kick_out_self, |ctx, _lib, l| {
    // Original JX1 `KickOutSelf()` forced a relog to re-sync skill/stat tables after Tẩy Tủy;
    // our server syncs skills live via `skills_changed`, so avoid dropping the connection.
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.outcome.skills_changed = true;
    }
    0
});

lua_cb!(cb_update_skill, |ctx, _lib, l| {
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.outcome.skills_changed = true;
    }
    0
});

fn read_stat_for_lua(stats: &CharacterStats, kind: StatKind, mode: i32) -> Option<i32> {
    let base = match kind {
        StatKind::Strength => stats.strength,
        StatKind::Dexterity => stats.dexterity,
        StatKind::Vitality => stats.vitality,
        StatKind::Energy => stats.energy,
    };
    match mode {
        0 => {
            let b = stats.compute_equip_bonuses();
            let bonus = match kind {
                StatKind::Strength => b.str_b,
                StatKind::Dexterity => b.dex_b,
                StatKind::Vitality => b.vit_b,
                StatKind::Energy => b.eng_b,
            };
            Some(base + bonus)
        }
        1 | 2 => Some(base),
        _ => None,
    }
}

lua_cb!(cb_get_strg, |ctx, lib, l| {
    let mode = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(v) = ctx.cur_player(l).and_then(|p| read_stat_for_lua(&p.stats, StatKind::Strength, mode)) {
        (lib.pushinteger)(l, v as i64);
    } else {
        (lib.pushnil)(l);
    }
    1
});

lua_cb!(cb_get_dex, |ctx, lib, l| {
    let mode = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(v) = ctx.cur_player(l).and_then(|p| read_stat_for_lua(&p.stats, StatKind::Dexterity, mode)) {
        (lib.pushinteger)(l, v as i64);
    } else {
        (lib.pushnil)(l);
    }
    1
});

lua_cb!(cb_get_vit, |ctx, lib, l| {
    let mode = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(v) = ctx.cur_player(l).and_then(|p| read_stat_for_lua(&p.stats, StatKind::Vitality, mode)) {
        (lib.pushinteger)(l, v as i64);
    } else {
        (lib.pushnil)(l);
    }
    1
});

lua_cb!(cb_get_eng, |ctx, lib, l| {
    let mode = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(v) = ctx.cur_player(l).and_then(|p| read_stat_for_lua(&p.stats, StatKind::Energy, mode)) {
        (lib.pushinteger)(l, v as i64);
    } else {
        (lib.pushnil)(l);
    }
    1
});

lua_cb!(cb_get_prop, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    (lib.pushinteger)(l, p.stats.attr_points as i64);
    1
});

lua_cb!(cb_add_strg, |ctx, lib, l| {
    let delta = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let tables = ctx.tables;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.adjust_stat_delta(StatKind::Strength, delta, tables);
    }
    0
});

lua_cb!(cb_add_dex, |ctx, lib, l| {
    let delta = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let tables = ctx.tables;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.adjust_stat_delta(StatKind::Dexterity, delta, tables);
    }
    0
});

lua_cb!(cb_add_vit, |ctx, lib, l| {
    let delta = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let tables = ctx.tables;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.adjust_stat_delta(StatKind::Vitality, delta, tables);
    }
    0
});

lua_cb!(cb_add_eng, |ctx, lib, l| {
    let delta = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    let tables = ctx.tables;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.view.stats.adjust_stat_delta(StatKind::Energy, delta, tables);
    }
    0
});

// `DisabledUseTownP(flag)` (`0x08145b90`): bit `0x0010_0000` in Task 135 (`SetDisabledFuncFlag`).
lua_cb!(cb_disabled_use_town_p, |ctx, lib, l| {
    if (lib.gettop)(l) <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let flag = (lib.tonumberx)(l, 1, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.view
        .stats
        .set_disabled_func_bit(crate::player::DISABLED_FUNC_TOWN_P, flag != 0);
    (lib.pushinteger)(l, 1);
    1
});

// `IsDisabledUseTownP()` (`0x08132990`): returns 1 if bit `0x0010_0000` is set, else 0.
lua_cb!(cb_is_disabled_use_town_p, |ctx, lib, l| {
    let disabled = ctx.cur_player(l).is_some_and(|p| p.stats.disabled_use_town_p);
    (lib.pushinteger)(l, i64::from(disabled));
    1
});

// `DisabledUseHeart(flag)` (`0x08145ab0`): bit `0x0020_0000` in Task 135 (`SetDisabledFuncFlag`).
lua_cb!(cb_disabled_use_heart, |ctx, lib, l| {
    if (lib.gettop)(l) <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let flag = (lib.tonumberx)(l, 1, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.view
        .stats
        .set_disabled_func_bit(crate::player::DISABLED_FUNC_HEART, flag != 0);
    (lib.pushinteger)(l, 1);
    1
});

// `IsDisabledUseHeart()` (`0x08145860`): returns 1 if bit `0x0020_0000` is set, else 0.
lua_cb!(cb_is_disabled_use_heart, |ctx, lib, l| {
    let disabled = ctx.cur_player(l).is_some_and(|p| p.stats.disabled_use_heart);
    (lib.pushinteger)(l, i64::from(disabled));
    1
});

// `DisabledStall(flag)` (`0x08145d50`): bit `0x0000_0800` in Task 135 (`SetDisabledFuncFlag`).
lua_cb!(cb_disabled_stall, |ctx, lib, l| {
    if (lib.gettop)(l) <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let flag = (lib.tonumberx)(l, 1, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.view
        .stats
        .set_disabled_func_bit(crate::player::DISABLED_FUNC_STALL, flag != 0);
    (lib.pushinteger)(l, 1);
    1
});

// `IsDisabledStall()` (`0x081456b0`): returns 1 if bit `0x0000_0800` is set, else 0.
lua_cb!(cb_is_disabled_stall, |ctx, lib, l| {
    let disabled = ctx.cur_player(l).is_some_and(|p| p.stats.disabled_stall);
    (lib.pushinteger)(l, i64::from(disabled));
    1
});

// `DisabledTeam(flag)` (`0x08132aa0`): bit `0x0000_0400` in Task 135 (`SetDisabledFuncFlag`).
lua_cb!(cb_disabled_team, |ctx, lib, l| {
    if (lib.gettop)(l) <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let flag = (lib.tonumberx)(l, 1, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.view
        .stats
        .set_disabled_func_bit(crate::player::DISABLED_FUNC_TEAM, flag != 0);
    (lib.pushinteger)(l, 1);
    1
});

// `IsDisabledTeam()` (`0x08145740`): returns 1 if bit `0x0400` is set, else 0.
lua_cb!(cb_is_disabled_team, |ctx, lib, l| {
    let disabled = ctx.cur_player(l).is_some_and(|p| p.stats.disabled_team);
    (lib.pushinteger)(l, i64::from(disabled));
    1
});

// `GetExpPercent()` (`0x0812e810` -> `KPlayer::GetExpPercent` `0x080bf7f0`): `-100..=100`.
lua_cb!(cb_get_exp_percent, |ctx, lib, l| {
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let pct = crate::pk::exp_percent(p.stats.exp, p.stats.next_exp);
    (lib.pushinteger)(l, pct as i64);
    1
});

lua_cb!(cb_get_player_rev, |ctx, lib, l| {
    let (wid, rev_id) = ctx.cur_player(l).map(|p| p.stats.rev_pos).unwrap_or((0, 0));
    (lib.pushinteger)(l, wid as i64);
    (lib.pushinteger)(l, rev_id as i64);
    2
});
// `AddLeadExp(amount)` (`0x08123270`): adds leadership experience to the player.
lua_cb!(cb_add_lead_exp, |ctx, lib, l| {
    let amount = (lib.tointegerx)(l, 1, ptr::null_mut()) as i64;
    if amount > 0 {
        let tables = ctx.tables;
        if let Some(slot) = ctx.cur_slot_mut(l) {
            let _ = slot.view.stats.add_lead_exp(amount, tables);
        }
    }
    0
});
