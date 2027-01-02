use super::*;
use crate::item::{ItemInstance, BAG_GRID_H, BAG_GRID_W, ITEM_GENRE_QUEST};
use std::sync::atomic::{AtomicU32, Ordering};

const QUESTKEY_CACHE_KEY: &str = r"\settings\item\questkey.txt";
const SCRIPT_TEMP_UID_MAX: u32 = 0xFFFE_FFFF;

static SCRIPT_TEMP_UID: AtomicU32 = AtomicU32::new(SCRIPT_TEMP_UID_BASE);

fn next_script_temp_uid() -> u32 {
    let span = SCRIPT_TEMP_UID_MAX - SCRIPT_TEMP_UID_BASE + 1;
    let raw = SCRIPT_TEMP_UID.fetch_add(1, Ordering::Relaxed);
    SCRIPT_TEMP_UID_BASE + (raw.wrapping_sub(SCRIPT_TEMP_UID_BASE) % span)
}

#[derive(Clone, Debug)]
struct QuestKeyEntry {
    name: String,
    genre: u8,
    detail: u16,
    particular: u16,
    icon: String,
    obj_idx: i32,
    width: u8,
    height: u8,
    price: i32,
}

enum QuestArg {
    Detail(u16),
    LegacyName(String),
}

fn ensure_questkey_tab<'a>(ctx: &'a mut ScriptCtx<'_>) -> Option<&'a TabFileData> {
    if !ctx.tab_files.contains_key(QUESTKEY_CACHE_KEY) {
        let text = ctx.root.read_text(QUESTKEY_CACHE_KEY).ok()?;
        let data = Rc::new(TabFileData {
            rows: parse_tab_rows(&text),
        });
        ctx.tab_files.insert(QUESTKEY_CACHE_KEY.to_string(), data);
    }
    ctx.tab_files.get(QUESTKEY_CACHE_KEY).map(Rc::as_ref)
}

fn tab_col_idx(headers: &[String], name: &str) -> Option<usize> {
    headers
        .iter()
        .position(|h| h.trim_start_matches('\u{feff}').trim() == name)
}

fn row_to_questkey(headers: &[String], row: &[String]) -> Option<QuestKeyEntry> {
    let name_col = tab_col_idx(headers, "名称")?;
    let name = row.get(name_col)?.trim();
    if name.is_empty() {
        return None;
    }
    let get_int = |col_name: &str, default: i32| -> i32 {
        tab_col_idx(headers, col_name)
            .and_then(|i| row.get(i))
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(default)
    };
    let get_str = |col_name: &str| -> String {
        tab_col_idx(headers, col_name)
            .and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let genre = get_int("道具种类", ITEM_GENRE_QUEST as i32).clamp(0, 255) as u8;
    let detail_raw = get_int("具体类别", -1);
    if detail_raw < 0 || detail_raw > u16::MAX as i32 {
        return None;
    }
    Some(QuestKeyEntry {
        name: name.to_string(),
        genre,
        detail: detail_raw as u16,
        particular: get_int("详细类别", 0).clamp(0, u16::MAX as i32) as u16,
        icon: get_str("动画文件名"),
        obj_idx: get_int("对应物件索引", 41).max(1),
        width: get_int("宽度", 1).clamp(1, BAG_GRID_W as i32) as u8,
        height: get_int("高度", 1).clamp(1, BAG_GRID_H as i32) as u8,
        price: get_int("价格", 0).max(0),
    })
}

fn find_questkey_by_detail(ctx: &mut ScriptCtx<'_>, detail: u16) -> Option<QuestKeyEntry> {
    let tab = ensure_questkey_tab(ctx)?;
    let headers = tab.rows.first()?;
    let detail_col = tab_col_idx(headers, "具体类别")?;
    for row in tab.rows.iter().skip(1) {
        let d = row
            .get(detail_col)
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(-1);
        if d == detail as i32 {
            if let Some(entry) = row_to_questkey(headers, row) {
                return Some(entry);
            }
        }
    }
    None
}

fn find_questkey_detail_by_name(ctx: &mut ScriptCtx<'_>, name: &str) -> Option<u16> {
    let target = name.trim();
    if target.is_empty() {
        return None;
    }
    let tab = ensure_questkey_tab(ctx)?;
    let headers = tab.rows.first()?;
    let name_col = tab_col_idx(headers, "名称")?;
    let detail_col = tab_col_idx(headers, "具体类别")?;
    for row in tab.rows.iter().skip(1) {
        let row_name = row.get(name_col).map(|s| s.trim()).unwrap_or("");
        if row_name.eq_ignore_ascii_case(target) {
            let d = row
                .get(detail_col)
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(-1);
            if d >= 0 && d <= u16::MAX as i32 {
                return Some(d as u16);
            }
        }
    }
    None
}

fn build_quest_item(entry: &QuestKeyEntry, uid: u32) -> ItemInstance {
    ItemInstance {
        uid,
        name: entry.name.clone(),
        genre: entry.genre,
        count: 1,
        detail: entry.detail,
        particular: entry.particular,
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
        price: entry.price,
        base_price: 0,
        icon: entry.icon.clone(),
        obj_idx: entry.obj_idx,
        min_dmg: 0,
        max_dmg: 0,
        defense: 0,
        attack_rating_pct: 0,
        durability: -1,
        max_durability: 0,
        width: entry.width,
        height: entry.height,
        grid_x: u8::MAX,
        grid_y: u8::MAX,
        grid_tab: 0,
        gold_id: 0,
        ma_levels: [0; 6],
        gold_set_id: 0,
        gold_set_total: 0,
        magic_level_sum: 0,
        magic: Vec::new(),
        magic_times: Vec::new(),
        forbit_sell: false,
        stack: jx_item::StackRule::NONE,
    }
}

/// Mirrors `jx_linux_y`'s shared arg parsing in `LuaAddEventItem` (`0x0812d420`),
/// `LuaDelItem` (`0x0812cb20`), `LuaDelItemEx` (`0x0812c900`), `LuaHaveItem` (`0x0812c7b0`),
/// `LuaGetTaskItemCount` (`0x0812cc30`), `LuaGetTaskItemCountEx` (`0x0812cd80`):
/// strings are resolved against `questkey.txt` `名称` -> `DetailType`; numbers (and numeric
/// strings) map directly to `DetailType`. Only unknown non-numeric strings fall back to the
/// legacy `event_items` map for synthetic tests.
unsafe fn resolve_quest_arg(ctx: &mut ScriptCtx<'_>, lib: &LuaLib, l: *mut c_void, idx: c_int) -> Option<QuestArg> {
    let ty = (lib.lua_type)(l, idx);
    if ty == LUA_TSTRING {
        let s = read_str(lib, l, idx)?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(n) = trimmed.parse::<i32>() {
            return (n >= 0 && n <= u16::MAX as i32).then_some(QuestArg::Detail(n as u16));
        }
        if let Some(detail) = find_questkey_detail_by_name(ctx, trimmed) {
            return Some(QuestArg::Detail(detail));
        }
        return Some(QuestArg::LegacyName(s));
    }
    if ty == LUA_TNUMBER {
        let mut ok: c_int = 0;
        let n = (lib.tonumberx)(l, idx, &mut ok);
        if ok == 0 || !n.is_finite() {
            return None;
        }
        let i = n.trunc() as i64;
        return (i >= 0 && i <= u16::MAX as i64).then_some(QuestArg::Detail(i as u16));
    }
    None
}

fn quest_count_for_arg(stats: &crate::player::CharacterStats, arg: &QuestArg) -> i32 {
    match arg {
        QuestArg::Detail(id) => {
            let bag_cnt = stats.quest_item_count(*id);
            let legacy_cnt = stats
                .event_items
                .get(&id.to_string())
                .copied()
                .unwrap_or(0)
                .max(0);
            bag_cnt + legacy_cnt
        }
        QuestArg::LegacyName(name) => stats.event_items.get(name).copied().unwrap_or(0).max(0),
    }
}

fn remove_quest_for_arg(stats: &mut crate::player::CharacterStats, arg: &QuestArg) -> (bool, bool) {
    match arg {
        QuestArg::Detail(id) => {
            if stats.remove_quest_item(*id) {
                return (true, true);
            }
            let key = id.to_string();
            if let Some(v) = stats.event_items.get_mut(&key) {
                if *v > 0 {
                    *v -= 1;
                    if *v == 0 {
                        stats.event_items.remove(&key);
                    }
                    return (true, false);
                }
            }
            (false, false)
        }
        QuestArg::LegacyName(name) => {
            if let Some(v) = stats.event_items.get_mut(name) {
                if *v > 0 {
                    *v -= 1;
                    if *v == 0 {
                        stats.event_items.remove(name);
                    }
                    return (true, false);
                }
            }
            (false, false)
        }
    }
}

unsafe fn add_event_item_impl(ctx: &mut ScriptCtx<'_>, lib: &LuaLib, l: *mut c_void) -> c_int {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    match arg {
        QuestArg::Detail(detail) => {
            let Some(entry) = find_questkey_by_detail(ctx, detail) else {
                (lib.pushinteger)(l, 0);
                return 1;
            };
            let Some(slot) = ctx.cur_slot_mut(l) else {
                (lib.pushinteger)(l, 0);
                return 1;
            };
            let item = build_quest_item(&entry, next_script_temp_uid());
            match slot.view.stats.add_to_bag(item) {
                Ok(_) => {
                    slot.outcome.bag_changed = true;
                    (lib.pushinteger)(l, 1);
                }
                Err(item) => {
                    slot.outcome.messages.push(format!(
                        "Hành trang đã đầy, không thể nhận [{}]!",
                        item.name
                    ));
                    (lib.pushinteger)(l, 0);
                }
            }
        }
        QuestArg::LegacyName(name) => {
            let Some(slot) = ctx.cur_slot_mut(l) else {
                (lib.pushinteger)(l, 0);
                return 1;
            };
            *slot.view.stats.event_items.entry(name).or_insert(0) += 1;
            (lib.pushinteger)(l, 1);
        }
    }
    1
}

// `LuaGetTaskItemCountEx` (`0x0812cd80`) -> `KItemList::GetTaskItemNumEx` (`0x08077fd0`).
lua_cb!(cb_get_item_count_ex, |ctx, lib, l| {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let cnt = ctx
        .cur_player(l)
        .map(|p| quest_count_for_arg(&p.stats, &arg))
        .unwrap_or(0);
    (lib.pushinteger)(l, i64::from(cnt));
    1
});

// `LuaDelItemEx` (`0x0812c900`) -> `KItemList::RemoveTaskItemEx` (`0x0807be00`).
lua_cb!(cb_del_item_ex, |ctx, lib, l| {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let (removed, bag_changed) = remove_quest_for_arg(&mut slot.view.stats, &arg);
    if bag_changed {
        slot.outcome.bag_changed = true;
    }
    (lib.pushinteger)(l, i64::from(removed));
    1
});

lua_cb!(cb_calc_item_count, |ctx, lib, l| {
    // `CalcItemCount(room, genre, detail, particular, level)`
    let genre = (lib.tointegerx)(l, 2, ptr::null_mut()) as i32;
    let detail = (lib.tointegerx)(l, 3, ptr::null_mut()) as i32;
    let particular = (lib.tointegerx)(l, 4, ptr::null_mut()) as i32;
    let level = (lib.tointegerx)(l, 5, ptr::null_mut()) as i32;
    let Some(p) = ctx.cur_player(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let count: i32 = p
        .stats
        .bag
        .iter()
        .filter(|it| {
            (genre < 0 || it.genre as i32 == genre)
                && (detail < 0 || it.detail as i32 == detail)
                && (particular < 0 || it.particular as i32 == particular)
                && (level < 0 || it.level == level)
        })
        .map(|it| (it.count as i32).max(1))
        .sum();
    (lib.pushinteger)(l, count as i64);
    1
});

lua_cb!(cb_consume_item, |ctx, lib, l| {
    // `ConsumeItem(room, count, genre, detail, particular, level)` -> 1 on success, 0 otherwise
    let need = (lib.tointegerx)(l, 2, ptr::null_mut()) as i32;
    let genre = (lib.tointegerx)(l, 3, ptr::null_mut()) as i32;
    let detail = (lib.tointegerx)(l, 4, ptr::null_mut()) as i32;
    let particular = (lib.tointegerx)(l, 5, ptr::null_mut()) as i32;
    let level = (lib.tointegerx)(l, 6, ptr::null_mut()) as i32;
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    if need <= 0 {
        (lib.pushinteger)(l, 1);
        return 1;
    }
    let matches = |it: &crate::item::ItemInstance| -> bool {
        (genre < 0 || it.genre as i32 == genre)
            && (detail < 0 || it.detail as i32 == detail)
            && (particular < 0 || it.particular as i32 == particular)
            && (level < 0 || it.level == level)
    };
    let avail: i32 = slot
        .view
        .stats
        .bag
        .iter()
        .filter(|it| matches(it))
        .map(|it| (it.count as i32).max(1))
        .sum();
    if avail < need {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let mut rem = need;
    let mut i = 0;
    while i < slot.view.stats.bag.len() && rem > 0 {
        if matches(&slot.view.stats.bag[i]) {
            let stack = (slot.view.stats.bag[i].count as i32).max(1);
            if stack <= rem {
                rem -= stack;
                slot.view.stats.bag.remove(i);
                continue;
            } else {
                slot.view.stats.bag[i].count = (stack - rem) as u16;
                rem = 0;
            }
        }
        i += 1;
    }
    slot.outcome.bag_changed = true;
    (lib.pushinteger)(l, 1);
    1
});

// `LuaAskClientForNumber(szCallback, nMin, nMax, szTitle)` (`0x08138c50`):
// requires 4 arguments; stores callback + bounds in `outcome.ask_number` for `asknum <val>`
// and also sends an F3 hint message for clients without a dedicated numeric-input dialog.
lua_cb!(cb_ask_client_for_number, |ctx, lib, l| {
    let top = (lib.gettop)(l);
    let cb = if top >= 1 {
        read_str(lib, l, 1).unwrap_or_default().trim().to_string()
    } else {
        String::new()
    };
    let min = if top >= 2 {
        (lib.tonumberx)(l, 2, ptr::null_mut()) as i32
    } else {
        0
    };
    let max = if top >= 3 {
        (lib.tonumberx)(l, 3, ptr::null_mut()) as i32
    } else {
        0
    };
    let title = if top >= 4 {
        read_str(lib, l, 4).unwrap_or_default()
    } else {
        String::new()
    };
    if let Some(slot) = ctx.cur_slot_mut(l) {
        if top >= 4 && !cb.is_empty() {
            slot.outcome.ask_number = Some((cb, min, max, title));
        }
        slot.outcome
            .messages
            .push("Hãy mở bảng Nhân Vật (phím F3) để trực tiếp cộng điểm tiềm năng.".to_string());
    }
    0
});

lua_cb!(cb_add_gold_item, |ctx, lib, l| {
    let top = (lib.gettop)(l);
    let gold_id = if top >= 2 {
        (lib.tointegerx)(l, 2, ptr::null_mut()) as i32
    } else if top == 1 {
        (lib.tointegerx)(l, 1, ptr::null_mut()) as i32
    } else {
        0
    };
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    if gold_id > 0 {
        slot.outcome.gold_items.push(gold_id);
        (lib.pushinteger)(l, 1);
    } else {
        (lib.pushinteger)(l, 0);
    }
    1
});

lua_cb!(cb_set_tire_time, |_ctx, _lib, _l| { 0 });

// `LuaAddEventItem` (`0x0812d420`): creates `genre = 4` item from `questkey.txt` via
// `KItemSet::Add` (`0x08083e80`) -> `KPlayer::AddItemOnBody` (`0x080c68b0`).
// On full bag calls `KItemSet::Remove` (`0x080825b0`) and returns 0.
lua_cb!(cb_add_event_item, |ctx, lib, l| {
    add_event_item_impl(ctx, lib, l)
});

// `LuaAddItem` (`0x0812e1c0`) -> `_AddItem(L, 0, 0, 0)` (`0x0812e000`).
lua_cb!(cb_add_item, |ctx, lib, l| {
    let top = (lib.gettop)(l);
    if top < 2 {
        return add_event_item_impl(ctx, lib, l);
    }
    let genre = (lib.tointegerx)(l, 1, ptr::null_mut()).clamp(0, 255) as u8;
    let detail = (lib.tointegerx)(l, 2, ptr::null_mut()).clamp(0, u16::MAX as i64) as u16;
    let particular = if top >= 3 {
        (lib.tointegerx)(l, 3, ptr::null_mut()).clamp(0, u16::MAX as i64) as u16
    } else {
        0
    };
    let level = if top >= 4 {
        (lib.tointegerx)(l, 4, ptr::null_mut()) as i32
    } else {
        1
    };
    let series = if top >= 5 {
        (lib.tointegerx)(l, 5, ptr::null_mut()).clamp(0, 4) as u8
    } else {
        0
    };
    let luck = if top >= 6 {
        (lib.tointegerx)(l, 6, ptr::null_mut()) as i32
    } else {
        0
    };
    let magic_levels = if top >= 12 {
        Some([
            (lib.tointegerx)(l, 7, ptr::null_mut()) as i32,
            (lib.tointegerx)(l, 8, ptr::null_mut()) as i32,
            (lib.tointegerx)(l, 9, ptr::null_mut()) as i32,
            (lib.tointegerx)(l, 10, ptr::null_mut()) as i32,
            (lib.tointegerx)(l, 11, ptr::null_mut()) as i32,
            (lib.tointegerx)(l, 12, ptr::null_mut()) as i32,
        ])
    } else if top >= 7 {
        let m0 = (lib.tointegerx)(l, 7, ptr::null_mut()) as i32;
        Some([m0; 6])
    } else {
        None
    };
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    slot.outcome.added_items.push(LuaAddItem {
        genre,
        detail,
        particular,
        level,
        series,
        luck,
        magic_levels,
    });
    (lib.pushinteger)(l, slot.outcome.added_items.len() as i64);
    1
});

// `LuaDelItem` (`0x0812cb20`) -> `KItemList::RemoveTaskItem` (`0x0807bfd0`).
lua_cb!(cb_del_item, |ctx, lib, l| {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let Some(slot) = ctx.cur_slot_mut(l) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let (removed, bag_changed) = remove_quest_for_arg(&mut slot.view.stats, &arg);
    if bag_changed {
        slot.outcome.bag_changed = true;
    }
    (lib.pushinteger)(l, i64::from(removed));
    1
});

// `LuaGetTaskItemCount` (`0x0812cc30`) -> `KItemList::GetTaskItemNum` (`0x080780e0`).
lua_cb!(cb_get_item_count, |ctx, lib, l| {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let cnt = ctx
        .cur_player(l)
        .map(|p| quest_count_for_arg(&p.stats, &arg))
        .unwrap_or(0);
    (lib.pushinteger)(l, i64::from(cnt));
    1
});

// `LuaHaveItem` (`0x0812c7b0`) -> `KItemList::IsTaskItemExist` (`0x08078160`).
// Returns 1 or 0, never the count. Scripts test `HaveItem(x) == 1`.
lua_cb!(cb_have_item, |ctx, lib, l| {
    let Some(arg) = resolve_quest_arg(ctx, lib, l, 1) else {
        (lib.pushinteger)(l, 0);
        return 1;
    };
    let has = ctx
        .cur_player(l)
        .is_some_and(|p| quest_count_for_arg(&p.stats, &arg) > 0);
    (lib.pushinteger)(l, i64::from(has));
    1
});

lua_cb!(cb_sale, |ctx, lib, l| {
    let shop_id = (lib.tointegerx)(l, 1, ptr::null_mut()) as i32;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.outcome.open_shop = Some(shop_id);
    }
    0
});

// `LuaFoundryItem` (`0x08128450`): tells the client to open the window.
lua_cb!(cb_foundry_item, |ctx, _lib, l| {
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.outcome.open_enchase = true;
    }
    0
});

lua_cb!(cb_open_box, |ctx, _lib, l| {
    // Mirrors `LuaOpenBox` (`0x0813ee70`): refuse when player is in fight mode (`m_FightMode != 0`).
    if let Some(slot) = ctx.cur_slot_mut(l) {
        if slot.view.stats.fight_state == 0 {
            slot.outcome.open_box = true;
        }
    }
    0
});

lua_cb!(cb_open_datau, |ctx, _lib, l| {
    if let Some(slot) = ctx.cur_slot_mut(l) {
        slot.outcome.open_datau = true;
    }
    0
});

lua_cb!(cb_get_give_item_unit, |_ctx, lib, l| {
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    let uid = GIVE_ITEMS.with(|g| {
        if idx >= 1 {
            g.borrow().get(idx as usize - 1).copied().unwrap_or(0)
        } else {
            0
        }
    });
    (lib.pushinteger)(l, uid as i64);
    1
});

lua_cb!(cb_get_item_prop, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaGetItemProp` (`0x081399a0`): returns
    // (genre, detail, particular, level, series, nLuck).
    // Note: `ItemInstance` does not currently store `m_GeneratorParam.nLuck` (+0x200);
    // `seasonnpc.lua` / `tasklink_head.lua` ignore `nLuck`, so the 6th return value is 0.
    let uid = (lib.tointegerx)(l, 1, ptr::null_mut()) as u32;
    if let Some(it) = ctx
        .cur_player(l)
        .and_then(|p| p.stats.bag.iter().find(|it| it.uid == uid))
    {
        (lib.pushinteger)(l, it.genre as i64);
        (lib.pushinteger)(l, it.detail as i64);
        (lib.pushinteger)(l, it.particular as i64);
        (lib.pushinteger)(l, it.level as i64);
        (lib.pushinteger)(l, it.series as i64);
        (lib.pushinteger)(l, 0);
        6
    } else {
        for _ in 0..6 {
            (lib.pushinteger)(l, 0);
        }
        6
    }
});

lua_cb!(cb_get_item_magic_attrib, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaGetItemMagicAttrib` (`0x08138770`): only equipment (`genre == 0`)
    // and 1-based slot index `1..=6` return (nAttribType, nValue[0], nValue[1], nValue[2]).
    // Note: `MagicLine` stores `(attr_id, val, param3)` without `nValue[1]` (`p2` at +0x08),
    // and `tasklink_head.lua` only compares `magictype` and `p1`, so `p2` returns 0.
    let uid = (lib.tointegerx)(l, 1, ptr::null_mut()) as u32;
    let idx = (lib.tointegerx)(l, 2, ptr::null_mut());
    if let Some(m) = (1..=6)
        .contains(&idx)
        .then(|| {
            ctx.cur_player(l).and_then(|p| {
                p.stats
                    .bag
                    .iter()
                    .find(|it| it.uid == uid && it.genre == crate::item::ITEM_GENRE_EQUIP)
            })
        })
        .flatten()
        .and_then(|it| it.magic.get(idx as usize - 1))
    {
        (lib.pushinteger)(l, m.attr_id as i64);
        (lib.pushinteger)(l, m.val as i64);
        (lib.pushinteger)(l, 0);
        (lib.pushinteger)(l, m.param3 as i64);
    } else {
        for _ in 0..4 {
            (lib.pushinteger)(l, 0);
        }
    }
    4
});

lua_cb!(cb_get_item_stack_count, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaGetItemStackCount` (`0x08115fd0`):
    // requires 1 argument (`lua_gettop == 1`), returns `-1` if missing or invalid item index,
    // otherwise returns `m_nStackNum` (+0x218, clamped to >= 1).
    if (lib.gettop)(l) != 1 {
        (lib.pushnumber)(l, -1.0);
        return 1;
    }
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    if idx <= 0 {
        (lib.pushnumber)(l, -1.0);
        return 1;
    }
    let uid = idx as u32;
    let stack = ctx.cur_player(l).and_then(|p| {
        p.stats
            .bag
            .iter()
            .chain(p.stats.equipped.iter().flatten())
            .find(|it| it.uid == uid)
            .map(|it| it.count.max(1) as f64)
    });
    (lib.pushnumber)(l, stack.unwrap_or(-1.0));
    1
});

lua_cb!(cb_get_item_param, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaGetItemParamLevel` (`0x08117530`, registered as `GetItemParam`):
    // requires >= 2 args (`nItemIdx`, 1-based `nParam` in `1..=6`); returns
    // `Item[nIdx].m_GeneratorParam.nGeneratorLevel[nParam - 1]` (`+0x1e4 + (nParam - 1)*4`),
    // or `0` on missing args / invalid index / out-of-range param.
    if (lib.gettop)(l) < 2 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    if idx <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let param = (lib.tointegerx)(l, 2, ptr::null_mut());
    if !(1..=6).contains(&param) {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let uid = idx as u32;
    let val = ctx
        .cur_player(l)
        .and_then(|p| {
            p.stats
                .bag
                .iter()
                .chain(p.stats.equipped.iter().flatten())
                .chain(p.stats.store_box.iter())
                .find(|it| it.uid == uid)
                .map(|it| it.ma_levels[(param - 1) as usize] as i64)
        })
        .unwrap_or(0);
    (lib.pushinteger)(l, val);
    1
});

lua_cb!(cb_get_item_name, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaGetItemName` (`0x08118260`, registered as `GetItemName`):
    // requires >= 1 arg (`nItemIdx`); pushes `Item[nIdx].m_CommonAttrib.szItemName` (`+0x2c`),
    // or `nil` when missing / invalid index / not found.
    if (lib.gettop)(l) < 1 {
        (lib.pushnil)(l);
        return 1;
    }
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    if idx <= 0 {
        (lib.pushnil)(l);
        return 1;
    }
    let uid = idx as u32;
    let name = ctx.cur_player(l).and_then(|p| {
        p.stats
            .bag
            .iter()
            .chain(p.stats.equipped.iter().flatten())
            .chain(p.stats.store_box.iter())
            .find(|it| it.uid == uid)
            .map(|it| it.name.clone())
    });
    if let Some(name) = name {
        push_str(lib, l, &name);
    } else {
        (lib.pushnil)(l);
    }
    1
});

lua_cb!(cb_set_spec_item_param, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaSetSpecItemParam` (`0x08137830`, registered as `SetSpecItemParam`):
    // requires >= 3 args (`nItemIdx`, 1-based `nParam` in `1..=6`, `nVal`).
    // Refuses equipment (`m_CommonAttrib.nItemGenre == 0`, checked at `0x081378d3`).
    // Writes `Item[nIdx].m_GeneratorParam.nGeneratorLevel[nParam - 1]` and returns `1`,
    // or returns `0` on failure.
    if (lib.gettop)(l) < 3 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    if idx <= 0 {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let param = (lib.tointegerx)(l, 2, ptr::null_mut());
    let val = (lib.tointegerx)(l, 3, ptr::null_mut());
    if !(1..=6).contains(&param) {
        (lib.pushinteger)(l, 0);
        return 1;
    }
    let uid = idx as u32;
    let ok = ctx
        .cur_slot_mut(l)
        .and_then(|slot| {
            slot.view
                .stats
                .bag
                .iter_mut()
                .chain(slot.view.stats.equipped.iter_mut().flatten())
                .chain(slot.view.stats.store_box.iter_mut())
                .find(|it| it.uid == uid)
        })
        .is_some_and(|it| {
            if it.genre == crate::item::ITEM_GENRE_EQUIP {
                return false;
            }
            it.ma_levels[(param - 1) as usize] =
                val.clamp(i16::MIN as i64, i16::MAX as i64) as i16;
            true
        });
    (lib.pushinteger)(l, i64::from(ok));
    1
});

lua_cb!(cb_sync_item, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaSyncItem` (`0x08127060`, registered as `SyncItem`):
    // calls `KItemList::SyncItem(nGameItemIdx)` (`0x080786c0`) if `nPlayerIdx > 0 && nItemIdx > 0`
    // and the item is owned by the player (`FindSame != 0`). Returns 0 values.
    if (lib.gettop)(l) < 1 {
        return 0;
    }
    let idx = (lib.tointegerx)(l, 1, ptr::null_mut());
    if idx > 0 {
        let uid = idx as u32;
        if let Some(slot) = ctx.cur_slot_mut(l) {
            let owned = slot
                .view
                .stats
                .bag
                .iter()
                .chain(slot.view.stats.equipped.iter().flatten())
                .any(|it| it.uid == uid);
            if owned {
                slot.outcome.bag_changed = true;
            }
        }
    }
    0
});

lua_cb!(cb_remove_item_by_index, |ctx, lib, l| {
    // Verified `jx_linux_y::LuaRemoveItemByIndex` (`0x081270e0`): calls
    // `KItemList::Remove(int)` (`0x0807af60`) and `KItemSet::Remove(idx, player, 0x0d, 1)`
    // (`0x080825b0`). Removes the entire `KItem` slot/stack from the player's inventory
    // (does not decrement count by 1, and is not restricted to `GIVE_ITEMS`).
    let uid = (lib.tointegerx)(l, 1, ptr::null_mut()) as u32;
    let mut removed = false;
    if let Some(slot) = ctx.cur_slot_mut(l) {
        if let Some(pos) = slot.view.stats.bag.iter().position(|it| it.uid == uid) {
            slot.view.stats.bag.remove(pos);
            slot.outcome.bag_changed = true;
            removed = true;
        }
    }
    (lib.pushinteger)(l, i64::from(removed));
    1
});

lua_cb!(cb_noop_zero, |_ctx, lib, l| {
    (lib.pushinteger)(l, 0);
    1
});
