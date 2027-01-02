//! Module `activity-guide`: Hướng dẫn hoạt động SHXT (lịch hoạt động theo giờ,
//! số lượt hằng ngày thật của nhân vật và dữ liệu Tra cứu chuẩn Sơn Hà Xã Tắc).
//!
//! Phạm vi tuân thủ `AGENTS.md`:
//! - Theo giờ (3): Tống Kim (`10:50, 12:50, 16:50, 22:00`), Phong Lăng Độ (giờ chẵn),
//!   Boss Hoàng Kim (`19:30, 21:00, 23:00`).
//! - Hằng ngày (3): Vượt Ải (`Nhiếp Thí Trần`, `X/2`), Nhiệm vụ Sát thủ
//!   (`Nhiếp Thí Trần`, `X/8`), Nhiệm vụ Dã Tẩu (`Dã Tẩu`, `X/40`).
//! - Tra cứu (4 nhóm): `hd` (Hoạt động), `roi` (Rơi đồ từ quái), `vat` (Vật phẩm),
//!   `chiso` (Chỉ số & thuộc tính).
//! - Không chứa bất kỳ nội dung hậu SHXT nào.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use jx_data::DataRoot;

use super::{Call, ServerModule, WorldData};
use crate::listen::World;
use crate::map_names::MapNames;

const VN_TZ_OFFSET_MIN: i32 = 7 * 60;
const VN_TZ_OFFSET_MS: i64 = (VN_TZ_OFFSET_MIN as i64) * 60_000;
const DAY_MS: i64 = 86_400_000;
const MIN_MS: i64 = 60_000;
const GAME_FPS: u64 = 18;

// Lịch chuẩn SHXT.
const TONG_KIM_TIMES: [(u32, u32); 4] = [(10, 50), (12, 50), (16, 50), (22, 0)];
const TONG_KIM_SIGNUP_MIN: i64 = 5;
const TONG_KIM_FIGHT_MIN: i64 = 30;
const TONG_KIM_WORLDS: &[i32] = &[323, 324, 325, 380, 381, 382, 383, 384, 385, 386];

const PLD_SIGNUP_MIN: i64 = 10;
const PLD_DURATION_MIN: i64 = 39;
const PLD_BOAT_WORLDS: &[i32] = &[337, 338, 339];
const PLD_MISSION_ID: u32 = 15;
const PLD_MS_STATE: usize = 1;
const PLD_MS_TIMEACC_1MIN: usize = 2;

const BOSS_HK_TIMES: [(u32, u32); 3] = [(19, 30), (21, 0), (23, 0)];
const BOSS_HK_LIFE_MIN: i64 = 120;
const BOSS_HK_TEMPLATE_MIN: i32 = 741;
const BOSS_HK_TEMPLATE_MAX: i32 = 760;

// Task IDs đối chiếu trực tiếp từ script SHXT trong `data/server/script/`.
const TASK_COT_REMAIN: i32 = 1550; // dragonboat_main.lua
const TASK_COT_DATE: i32 = 1551; // dragonboat_main.lua (`%y%m%d`)
const COT_DAILY_LIMIT: i32 = 2;
const COT_MISSION_ID: u32 = 22;
const COT_WORLD_MIN: i32 = 464;
const COT_WORLD_MAX: i32 = 495;
const COT_VARV_STATE: usize = 4;

const TASK_KILLER_ACTIVE: i32 = 1082; // nieshichen.lua
const TASK_KILLER_DATE: i32 = 1192; // nieshichen.lua (`%y%m%d`)
const TASK_KILLER_COUNT: i32 = 1193; // nieshichen.lua
const KILLER_DAILY_LIMIT: i32 = 8;

const TASK_DATAU_DATE: i32 = 2419; // seasonnpc.lua (`%y%m%d`)
const TASK_DATAU_COUNT: i32 = 2420; // seasonnpc.lua
const DATAU_DAILY_LIMIT: i32 = 40;

#[derive(Clone, Debug, Default)]
struct LookupCat {
    id: String,
    name: String,
}

#[derive(Clone, Debug, Default)]
struct LookupEntry {
    id: String,
    cat_id: String,
    lich_id: String,
    title: String,
    summary: String,
    keywords: String,
    details: Vec<(String, String)>,
    blocks: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, Default)]
struct LookupCatalog {
    cats: Vec<LookupCat>,
    entries: Vec<LookupEntry>,
}

#[derive(Default)]
struct GuideData {
    map_names: MapNames,
    lookup: LookupCatalog,
}

#[derive(Default)]
pub(crate) struct ActivityGuideModule {
    data: RwLock<GuideData>,
}

impl ActivityGuideModule {
    fn ensure_lookup_loaded(&self, world: &World) -> LookupCatalog {
        if let Ok(guard) = self.data.read() {
            if !guard.lookup.cats.is_empty() {
                return guard.lookup.clone();
            }
        }
        let lookup = match world.root.lock() {
            Ok(root) => build_lookup_catalog(&root, None),
            Err(_) => build_fallback_lookup(),
        };
        if let Ok(mut guard) = self.data.write() {
            if guard.lookup.cats.is_empty() {
                guard.lookup = lookup.clone();
            }
        }
        lookup
    }
}

impl ServerModule for ActivityGuideModule {
    fn id(&self) -> &'static str {
        "activity-guide"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["activity_schedule", "activity_lookup"]
    }

    fn load(&self, data: &WorldData) {
        let lookup = build_lookup_catalog(data.root, Some(data.map_names));
        if let Ok(mut guard) = self.data.write() {
            guard.map_names = data.map_names.clone();
            guard.lookup = lookup;
        }
    }

    fn command(&self, world: &World, call: &Call) -> String {
        match call.name {
            "activity_schedule" => {
                let now_ms = current_unix_ms();
                let map_names = self
                    .data
                    .read()
                    .map(|g| g.map_names.clone())
                    .unwrap_or_default();
                let tasks = world
                    .accounts
                    .lock()
                    .ok()
                    .and_then(|accs| {
                        accs.get(call.account)
                            .and_then(|a| a.role.as_ref())
                            .map(|r| r.stats.tasks.clone())
                    })
                    .unwrap_or_default();
                build_schedule_response(world, &map_names, &tasks, now_ms)
            }
            "activity_lookup" => {
                let catalog = self.ensure_lookup_loaded(world);
                format_lookup_response(&catalog)
            }
            _ => "fail unknown\n".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Thời gian & toán lịch dân dụng (không cần crate `chrono`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CivilDate {
    year: i32,
    month: u32,
    day: u32,
    weekday: u32, // 0 = Chủ nhật .. 6 = Thứ bảy
    hour: u32,
    minute: u32,
}

fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Howard Hinnant's `civil_from_days` algorithm (UTC+7).
fn vn_civil_from_ms(unix_ms: i64) -> CivilDate {
    let shifted = unix_ms + VN_TZ_OFFSET_MS;
    let days = shifted.div_euclid(DAY_MS);
    let rem_ms = shifted.rem_euclid(DAY_MS);
    let hour = (rem_ms / 3_600_000) as u32;
    let minute = ((rem_ms % 3_600_000) / MIN_MS) as u32;
    // 1970-01-01 là Thứ Năm (weekday = 4).
    let weekday = (days + 4).rem_euclid(7) as u32;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u32; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    CivilDate {
        year,
        month: m,
        day: d,
        weekday,
        hour,
        minute,
    }
}

/// Ngày `YYMMDD` khớp `tonumber(GetLocalDate("%y%m%d"))` trong Lua SHXT.
fn yymmdd(date: CivilDate) -> i32 {
    let yy = date.year.rem_euclid(100);
    yy * 10_000 + (date.month as i32) * 100 + (date.day as i32)
}

/// Ngày `YYYYMMDD` phòng trường hợp dữ liệu cũ lưu 4 chữ số năm.
fn yyyymmdd(date: CivilDate) -> i32 {
    date.year * 10_000 + (date.month as i32) * 100 + (date.day as i32)
}

fn task_is_today(saved: i32, date: CivilDate) -> bool {
    saved > 0 && (saved == yymmdd(date) || saved == yyyymmdd(date))
}

/// Today's completed Dã Tẩu count (`task 2419` = date, `task 2420` = count, clamped to `0..=40`).
pub(crate) fn datau_daily_done(tasks: &HashMap<i32, i32>) -> i32 {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let today = vn_civil_from_ms(now_ms);
    let saved_date = tasks.get(&TASK_DATAU_DATE).copied().unwrap_or(0);
    if task_is_today(saved_date, today) {
        tasks
            .get(&TASK_DATAU_COUNT)
            .copied()
            .unwrap_or(0)
            .clamp(0, DATAU_DAILY_LIMIT)
    } else {
        0
    }
}

fn vn_start_of_day_ms(unix_ms: i64) -> i64 {
    let shifted = unix_ms + VN_TZ_OFFSET_MS;
    let day_idx = shifted.div_euclid(DAY_MS);
    day_idx * DAY_MS - VN_TZ_OFFSET_MS
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TimedWindow {
    status: &'static str, // "active" | "upcoming" | "ended"
    start_ms: i64,
    end_ms: i64,
    next_ms: i64,
}

/// Tính cửa sổ hiện tại/kế tiếp cho một danh sách khung giờ lặp mỗi ngày theo giờ VN.
fn compute_daily_window(now_ms: i64, times: &[(u32, u32)], duration_min: i64) -> TimedWindow {
    let dur_ms = duration_min.max(1) * MIN_MS;
    let today_start = vn_start_of_day_ms(now_ms);
    let mut active: Option<(i64, i64)> = None;
    let mut next: Option<i64> = None;

    for day_offset in -1..=2 {
        let day_ms = today_start + day_offset * DAY_MS;
        for &(h, m) in times {
            let start = day_ms + (h as i64) * 3_600_000 + (m as i64) * MIN_MS;
            let end = start + dur_ms;
            if start <= now_ms && now_ms < end {
                active = Some((start, end));
            } else if start > now_ms && next.map_or(true, |n| start < n) {
                next = Some(start);
            }
        }
    }

    if let Some((start_ms, end_ms)) = active {
        TimedWindow {
            status: "active",
            start_ms,
            end_ms,
            next_ms: next.unwrap_or(0),
        }
    } else if let Some(next_ms) = next {
        TimedWindow {
            status: "upcoming",
            start_ms: 0,
            end_ms: 0,
            next_ms,
        }
    } else {
        TimedWindow {
            status: "ended",
            start_ms: 0,
            end_ms: 0,
            next_ms: 0,
        }
    }
}

fn even_hour_times() -> Vec<(u32, u32)> {
    (0..12).map(|i| (i * 2, 0)).collect()
}

// ---------------------------------------------------------------------------
// Định dạng giao thức text
// ---------------------------------------------------------------------------

fn sanitize(raw: &str) -> String {
    raw.replace(['|', '\r', '\n'], " ").trim().to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TimedRow {
    id: &'static str,
    name: &'static str,
    schedule: &'static str,
    status: &'static str,
    start_ms: i64,
    end_ms: i64,
    next_ms: i64,
    live_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DailyRow {
    id: &'static str,
    name: &'static str,
    npc: &'static str,
    done: i32,
    max: i32,
    note: String,
}

fn evaluate_tong_kim(world: &World, now_ms: i64) -> TimedRow {
    let win = compute_daily_window(
        now_ms,
        &TONG_KIM_TIMES,
        TONG_KIM_SIGNUP_MIN + TONG_KIM_FIGHT_MIN,
    );

    let mut live_note = String::new();
    let mut live_active = false;
    let mut live_end_ms = win.end_ms;

    if let Ok(battles) = world.battles.lock() {
        for &wid in TONG_KIM_WORLDS {
            if let Some(bw) = battles.world(wid) {
                if bw.rest_time > 0 {
                    live_active = true;
                    let remain_min = (bw.rest_time as i64 + 59) / 60;
                    live_end_ms = now_ms + (bw.rest_time as i64) * 1000;
                    live_note = if bw.mission_name.is_empty() {
                        format!("Đang chiến đấu — còn {remain_min} phút")
                    } else {
                        format!("{} — còn {remain_min} phút", bw.mission_name)
                    };
                    break;
                }
            }
        }
    }

    if !live_active {
        if let Ok(missions) = world.missions.lock() {
            for &wid in TONG_KIM_WORLDS {
                if let Some(((_, _), ms)) = missions
                    .active
                    .iter()
                    .find(|((w, _), _)| *w == wid)
                {
                    live_active = true;
                    let remain_frames = ms
                        .timers
                        .iter()
                        .flatten()
                        .map(|t| t.rest_frames)
                        .max()
                        .unwrap_or(0);
                    let remain_min = ((remain_frames / GAME_FPS) + 59) / 60;
                    if remain_frames > 0 {
                        live_end_ms = now_ms + ((remain_frames * 1000) / GAME_FPS) as i64;
                        live_note = format!("Đang mở báo danh/chiến trường — còn {remain_min} phút");
                    } else {
                        live_note = "Đang mở chiến trường Tống Kim".to_string();
                    }
                    break;
                }
            }
        }
    }

    let (status, start_ms, end_ms) = if live_active {
        (
            "active",
            if win.start_ms > 0 { win.start_ms } else { now_ms },
            if live_end_ms > now_ms {
                live_end_ms
            } else {
                now_ms + (TONG_KIM_SIGNUP_MIN + TONG_KIM_FIGHT_MIN) * MIN_MS
            },
        )
    } else if win.status == "active" {
        let elapsed_min = (now_ms - win.start_ms) / MIN_MS;
        let remain_min = ((win.end_ms - now_ms + MIN_MS - 1) / MIN_MS).max(1);
        live_note = if elapsed_min < TONG_KIM_SIGNUP_MIN {
            format!(
                "Đang báo danh — khai chiến sau {} phút",
                (TONG_KIM_SIGNUP_MIN - elapsed_min).max(1)
            )
        } else {
            format!("Đang chiến đấu — còn {remain_min} phút")
        };
        ("active", win.start_ms, win.end_ms)
    } else {
        (win.status, win.start_ms, win.end_ms)
    };

    TimedRow {
        id: "tong_kim",
        name: "Tống Kim",
        schedule: "10:50, 12:50, 16:50, 22:00",
        status,
        start_ms,
        end_ms,
        next_ms: win.next_ms,
        live_note,
    }
}

fn evaluate_phong_lang_do(world: &World, now_ms: i64) -> TimedRow {
    let times = even_hour_times();
    let win = compute_daily_window(now_ms, &times, PLD_DURATION_MIN);

    let mut live_note = String::new();
    let mut live_active = false;
    let mut live_end_ms = win.end_ms;

    if let Ok(missions) = world.missions.lock() {
        for &wid in PLD_BOAT_WORLDS {
            if let Some(ms) = missions.active.get(&(wid, PLD_MISSION_ID)) {
                let state = ms.get_value(PLD_MS_STATE);
                if state > 0 {
                    live_active = true;
                    let elapsed_min = ms.get_value(PLD_MS_TIMEACC_1MIN) as i64;
                    let remain_min = (PLD_DURATION_MIN - elapsed_min).max(1);
                    live_end_ms = now_ms + remain_min * MIN_MS;
                    live_note = if elapsed_min < PLD_SIGNUP_MIN {
                        format!(
                            "Đang báo danh — thuyền chạy sau {} phút",
                            (PLD_SIGNUP_MIN - elapsed_min).max(1)
                        )
                    } else {
                        format!("Thuyền đang chạy — cập bờ sau {remain_min} phút")
                    };
                    break;
                }
            }
        }
    }

    let (status, start_ms, end_ms) = if live_active {
        (
            "active",
            if win.start_ms > 0 { win.start_ms } else { now_ms },
            live_end_ms,
        )
    } else if win.status == "active" {
        let elapsed_min = (now_ms - win.start_ms) / MIN_MS;
        let remain_min = ((win.end_ms - now_ms + MIN_MS - 1) / MIN_MS).max(1);
        live_note = if elapsed_min < PLD_SIGNUP_MIN {
            format!(
                "Đang báo danh — thuyền chạy sau {} phút",
                (PLD_SIGNUP_MIN - elapsed_min).max(1)
            )
        } else {
            format!("Thuyền đang chạy — cập bờ sau {remain_min} phút")
        };
        ("active", win.start_ms, win.end_ms)
    } else {
        (win.status, win.start_ms, win.end_ms)
    };

    TimedRow {
        id: "phong_lang_do",
        name: "Phong Lăng Độ",
        schedule: "Giờ chẵn",
        status,
        start_ms,
        end_ms,
        next_ms: win.next_ms,
        live_note,
    }
}

fn find_alive_boss_hk<'a>(
    npcs: impl IntoIterator<Item = (i32, i32, i32, i32, &'a str)>,
    map_names: &MapNames,
) -> Vec<String> {
    let mut out = Vec::new();
    for (world, template, hp, hp_max, name) in npcs {
        if hp > 0 && (BOSS_HK_TEMPLATE_MIN..=BOSS_HK_TEMPLATE_MAX).contains(&template) {
            let hp_pct = if hp_max > 0 {
                ((hp as i64 * 100) / (hp_max as i64)).clamp(1, 100)
            } else {
                100
            };
            let map_label = map_names.label(world);
            out.push(format!("{name} ở {map_label} — máu {hp_pct}%"));
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

fn evaluate_boss_hk(world: &World, map_names: &MapNames, now_ms: i64) -> TimedRow {
    let win = compute_daily_window(now_ms, &BOSS_HK_TIMES, BOSS_HK_LIFE_MIN);
    let alive_desc = world
        .npcs
        .lock()
        .map(|npcs| {
            find_alive_boss_hk(
                npcs.iter()
                    .map(|n| (n.world, n.template, n.hp, n.hp_max, n.name.as_str())),
                map_names,
            )
        })
        .unwrap_or_default();

    let (status, start_ms, end_ms, live_note) = if !alive_desc.is_empty() {
        (
            "active",
            if win.start_ms > 0 { win.start_ms } else { now_ms },
            if win.end_ms > now_ms {
                win.end_ms
            } else {
                now_ms + BOSS_HK_LIFE_MIN * MIN_MS
            },
            alive_desc.join("; "),
        )
    } else if win.status == "active" {
        let remain_min = ((win.end_ms - now_ms + MIN_MS - 1) / MIN_MS).max(1);
        (
            "active",
            win.start_ms,
            win.end_ms,
            format!("Khung giờ Boss Hoàng Kim — còn {remain_min} phút"),
        )
    } else {
        (win.status, win.start_ms, win.end_ms, String::new())
    };

    TimedRow {
        id: "boss_hoang_kim",
        name: "Boss Hoàng Kim",
        schedule: "19:30, 21:00, 23:00",
        status,
        start_ms,
        end_ms,
        next_ms: win.next_ms,
        live_note,
    }
}

fn cot_open_room_note(world: &World) -> String {
    let Ok(missions) = world.missions.lock() else {
        return String::new();
    };
    let mut signup = 0usize;
    let mut running = 0usize;
    for wid in COT_WORLD_MIN..=COT_WORLD_MAX {
        if let Some(ms) = missions.active.get(&(wid, COT_MISSION_ID)) {
            match ms.get_value(COT_VARV_STATE) {
                1 => signup += 1,
                2 => running += 1,
                _ => {}
            }
        }
    }
    if signup > 0 {
        format!("{signup} phòng đang báo danh")
    } else if running > 0 {
        format!("{running} đội đang vượt ải")
    } else {
        String::new()
    }
}

fn compute_daily_rows(tasks: &HashMap<i32, i32>, today: CivilDate, cot_note: String) -> Vec<DailyRow> {
    // Vượt Ải: Task 1551 (date YYMMDD), Task 1550 (số lượt còn lại trong ngày, tối đa 2).
    let cot_date = tasks.get(&TASK_COT_DATE).copied().unwrap_or(0);
    let cot_done = if task_is_today(cot_date, today) {
        let remain = tasks.get(&TASK_COT_REMAIN).copied().unwrap_or(COT_DAILY_LIMIT);
        (COT_DAILY_LIMIT - remain).clamp(0, COT_DAILY_LIMIT)
    } else {
        0
    };

    // Nhiệm vụ Sát thủ: Task 1192 (date YYMMDD), Task 1193 (đã làm), Task 1082 (đang nhận).
    let killer_date = tasks.get(&TASK_KILLER_DATE).copied().unwrap_or(0);
    let killer_done = if task_is_today(killer_date, today) {
        tasks
            .get(&TASK_KILLER_COUNT)
            .copied()
            .unwrap_or(0)
            .clamp(0, KILLER_DAILY_LIMIT)
    } else {
        0
    };
    let killer_note = if tasks.get(&TASK_KILLER_ACTIVE).copied().unwrap_or(0) > 0 {
        "Đang nhận mục tiêu sát thủ".to_string()
    } else {
        String::new()
    };

    // Nhiệm vụ Dã Tẩu: Task 2419 (date YYMMDD), Task 2420 (đã làm, tối đa 40).
    let datau_date = tasks.get(&TASK_DATAU_DATE).copied().unwrap_or(0);
    let datau_done = if task_is_today(datau_date, today) {
        tasks
            .get(&TASK_DATAU_COUNT)
            .copied()
            .unwrap_or(0)
            .clamp(0, DATAU_DAILY_LIMIT)
    } else {
        0
    };

    vec![
        DailyRow {
            id: "vuot_ai",
            name: "Vượt Ải",
            npc: "Nhiếp Thí Trần",
            done: cot_done,
            max: COT_DAILY_LIMIT,
            note: cot_note,
        },
        DailyRow {
            id: "sat_thu",
            name: "Nhiệm vụ Sát thủ",
            npc: "Nhiếp Thí Trần",
            done: killer_done,
            max: KILLER_DAILY_LIMIT,
            note: killer_note,
        },
        DailyRow {
            id: "da_tau",
            name: "Nhiệm vụ Dã Tẩu",
            npc: "Dã Tẩu",
            done: datau_done,
            max: DATAU_DAILY_LIMIT,
            note: String::new(),
        },
    ]
}

fn build_schedule_response(
    world: &World,
    map_names: &MapNames,
    tasks: &HashMap<i32, i32>,
    now_ms: i64,
) -> String {
    let today = vn_civil_from_ms(now_ms);
    let timed = [
        evaluate_tong_kim(world, now_ms),
        evaluate_phong_lang_do(world, now_ms),
        evaluate_boss_hk(world, map_names, now_ms),
    ];
    let daily = compute_daily_rows(tasks, today, cot_open_room_note(world));

    let mut out = format!("act_now {now_ms}|{VN_TZ_OFFSET_MIN}\n");
    for t in &timed {
        out.push_str(&format!(
            "act_timed {}|{}|{}|{}|{}|{}|{}|{}\n",
            t.id,
            sanitize(t.name),
            sanitize(t.schedule),
            t.status,
            t.start_ms,
            t.end_ms,
            t.next_ms,
            sanitize(&t.live_note),
        ));
    }
    for d in &daily {
        out.push_str(&format!(
            "act_daily {}|{}|{}|{}|{}|{}\n",
            d.id,
            sanitize(d.name),
            sanitize(d.npc),
            d.done,
            d.max,
            sanitize(&d.note),
        ));
    }
    out.push_str("act_sched_end\nok activity_schedule\n");
    out
}

// ---------------------------------------------------------------------------
// Dựng dữ liệu Tra cứu chuẩn SHXT từ DataRoot
// ---------------------------------------------------------------------------

fn parse_droprate_summary(text: &str) -> Option<(usize, i32, i32, i32, i32)> {
    let mut in_main = false;
    let mut count = 0usize;
    let mut magic_rate = 0i32;
    let mut min_lv = 0i32;
    let mut max_lv = 0i32;
    let mut rand_range = 0i32;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_main = line.eq_ignore_ascii_case("[Main]");
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().parse::<i32>().unwrap_or(0);
            match key {
                "Count" => count = val.max(0) as usize,
                "MagicRate" => magic_rate = val,
                "RandRange" => rand_range = val,
                "MinItemLevel" => min_lv = val,
                "MaxItemLevel" => max_lv = val,
                _ => {}
            }
        }
    }
    (count > 0).then_some((count, rand_range, magic_rate, min_lv, max_lv))
}

fn build_killer_tiers_summary(root: &DataRoot) -> Vec<String> {
    let Ok(text) = root.read_text(r"\settings\task\tollgate\killer\killer.txt") else {
        return Vec::new();
    };
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let _header = lines.next();
    let rows: Vec<Vec<&str>> = lines
        .filter_map(|l| {
            let t = l.trim();
            (!t.is_empty()).then(|| t.split('\t').map(str::trim).collect())
        })
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (idx, lv) in (20..=90).step_by(10).enumerate() {
        let start = idx * 20;
        if start >= rows.len() {
            break;
        }
        let end = (start + 20).min(rows.len());
        let sample = rows[start..end]
            .iter()
            .filter_map(|r| r.get(1).copied())
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        let drop_info = root
            .read_text(&format!(r"\settings\droprate\boss\bosstask_lev{lv}.ini"))
            .ok()
            .and_then(|d| parse_droprate_summary(&d))
            .map(|(cnt, _, _, min_l, max_l)| {
                format!(" ({cnt} mục rơi, đồ cấp {min_l}–{max_l})")
            })
            .unwrap_or_default();
        out.push(format!(
            "Bậc cấp {lv}: {} boss — vd: {sample}{drop_info}",
            end - start
        ));
    }
    out
}

fn build_fallback_lookup() -> LookupCatalog {
    let cats = vec![
        LookupCat { id: "hd".into(), name: "Hoạt động".into() },
        LookupCat { id: "roi".into(), name: "Rơi đồ từ quái".into() },
        LookupCat { id: "vat".into(), name: "Vật phẩm".into() },
        LookupCat { id: "chiso".into(), name: "Chỉ số & thuộc tính".into() },
    ];

    let entries = vec![
        // --- Hoạt động (6 hoạt động SHXT) ---
        LookupEntry {
            id: "hd_tong_kim".into(),
            cat_id: "hd".into(),
            lich_id: "tong_kim".into(),
            title: "Tống Kim".into(),
            summary: "Chiến trường Tống – Kim chuẩn SHXT (Sơ/Trung/Cao).".into(),
            keywords: "tong kim chien truong tich luy quan nhu".into(),
            details: vec![
                ("Thời gian".into(), "10:50, 12:50, 16:50, 22:00 hằng ngày (báo danh 5 phút, đánh 30 phút).".into()),
                ("NPC".into(), "Mộ Binh Quan tại các thành thị & điểm báo danh.".into()),
                ("Điều kiện".into(), "Sơ cấp: 40–79 · Trung cấp: 80–119 · Cao cấp: 120 trở lên.".into()),
                ("Cách chơi".into(), "Chọn phe Tống hoặc Kim, tiêu diệt địch, giữ cờ và bảo vệ Nguyên Soái.".into()),
                ("Phần thưởng".into(), "Điểm tích lũy đổi kinh nghiệm, quân nhu và danh hiệu chiến trường.".into()),
            ],
            blocks: vec![
                ("h", "Khung giờ & phân cấp".into()),
                ("p", "Tống Kim mở vào <y>10:50, 12:50, 16:50, 22:00</y> mỗi ngày theo giờ máy chủ. Báo danh <g>5 phút</g>, thời gian giao chiến <g>30 phút</g>.".into()),
                ("li", "Sơ cấp (map 323): nhân vật cấp <y>40–79</y>.".into()),
                ("li", "Trung cấp (map 324): nhân vật cấp <y>80–119</y>.".into()),
                ("li", "Cao cấp (map 325): nhân vật cấp <y>120+</y>.".into()),
                ("h", "Quy tắc cơ bản".into()),
                ("p", "Chiến trường thuộc bản đồ PK phe phái; tích lũy điểm hạ địch để thăng chức và nhận thưởng sau trận.".into()),
            ],
        },
        LookupEntry {
            id: "hd_phong_lang_do".into(),
            cat_id: "hd".into(),
            lich_id: "phong_lang_do".into(),
            title: "Phong Lăng Độ".into(),
            summary: "Đón thuyền vượt sông tới bờ Bắc săn Thủy Tặc Đầu Lĩnh.".into(),
            keywords: "phong lang do thuyen lenh bai mat do thuy tac".into(),
            details: vec![
                ("Thời gian".into(), "Mỗi giờ chẵn (00:00 – 22:00). Báo danh 10 phút, cập bờ sau 39 phút.".into()),
                ("NPC".into(), "Thuyền Phu (bờ Nam Phong Lăng Độ).".into()),
                ("Điều kiện".into(), "Cần 1 Lệnh bài Phong Lăng Độ hoặc 200 Mật đồ thần bí.".into()),
                ("Cách chơi".into(), "Lên thuyền (tối đa 100 người/chuyến), chống lại 30 Thủy Tặc và Boss Thủy Tặc.".into()),
                ("Phần thưởng".into(), "Kinh nghiệm, rơi vật phẩm quý từ Thủy Tặc Đầu Lĩnh.".into()),
            ],
            blocks: vec![
                ("h", "Lịch chuyến thuyền".into()),
                ("p", "Thuyền xuất bến vào <y>mỗi giờ chẵn</y>. Thời gian báo danh <g>10 phút</g>, hành trình tới bờ Bắc mất <g>39 phút</g>.".into()),
                ("li", "Thuyền 1 (map 337): thượng du bờ Nam.".into()),
                ("li", "Thuyền 2 (map 338): trung du bờ Nam (cấm cừu sát).".into()),
                ("li", "Thuyền 3 (map 339): hạ du bờ Nam (cấm cừu sát).".into()),
                ("h", "Yêu cầu lên thuyền".into()),
                ("p", "Mang theo <y>Lệnh bài Phong Lăng Độ</y> hoặc <y>200 Mật đồ thần bí</y>. Không dùng được Thổ Địa Phù khi đang trên thuyền.".into()),
            ],
        },
        LookupEntry {
            id: "hd_boss_hk".into(),
            cat_id: "hd".into(),
            lich_id: "boss_hoang_kim".into(),
            title: "Boss Hoàng Kim".into(),
            summary: "Đại Boss Hoàng Kim xuất hiện tại các bản đồ cao cấp.".into(),
            keywords: "boss hoang kim dai ma ho duong mo cao quoc".into(),
            details: vec![
                ("Thời gian".into(), "19:30, 21:00, 23:00 hằng ngày (tồn tại tối đa 120 phút).".into()),
                ("Bản đồ".into(), "Mạc Bắc Thảo Nguyên, Trường Bạch Sơn, Phong Lăng Độ, Mạc Cao Quật, Tây Sơn Đảo.".into()),
                ("Điều kiện".into(), "Khuyến nghị tổ đội cấp 80+ đủ ngũ hành tương hỗ.".into()),
                ("Phần thưởng".into(), "Kinh nghiệm lớn, Thủy Tinh, bí kíp 9x và trang bị Hoàng Kim Môn Phái (HKMP).".into()),
            ],
            blocks: vec![
                ("h", "Khung giờ xuất hiện".into()),
                ("p", "Boss Hoàng Kim xuất hiện theo thông báo hệ thống tại các mốc <y>19:30, 21:00, 23:00</y>.".into()),
                ("li", "Chú ý thông báo kênh thế giới để nắm đúng tên boss và bản đồ.".into()),
                ("li", "Giới hạn trang bị SHXT cao nhất: <g>Hoàng Kim Môn Phái (HKMP)</g>.".into()),
            ],
        },
        LookupEntry {
            id: "hd_vuot_ai".into(),
            cat_id: "hd".into(),
            lich_id: "vuot_ai".into(),
            title: "Vượt Ải (Thách thức thời gian)".into(),
            summary: "Tổ đội 4–8 người vượt 28 ải trong 30 phút.".into(),
            keywords: "vuot ai thach thuc thoi gian nhiep thi tran 28 ai".into(),
            details: vec![
                ("Thời gian".into(), "Báo danh đầu mỗi giờ (5 phút), giới hạn vượt ải 30 phút.".into()),
                ("NPC".into(), "Nhiếp Thí Trần (các thành thị).".into()),
                ("Điều kiện".into(), "Đội ≥ 4 người cùng bậc (Sơ: 50–89 / Cao: 90+), đội trưởng đóng 1 vạn lượng, mỗi người có 1 Sát Thủ Giản phù hợp.".into()),
                ("Lượt ngày".into(), "Tối đa 2 lượt/ngày mỗi nhân vật.".into()),
            ],
            blocks: vec![
                ("h", "Phân khu Sơ cấp & Cao cấp".into()),
                ("li", "Sơ cấp (map 464–479): cấp <y>50–89</y>, cần Sát Thủ Giản dưới cấp 90.".into()),
                ("li", "Cao cấp (map 480–495): cấp <y>90+</y>, cần Sát Thủ Giản cấp 90.".into()),
                ("h", "Mục tiêu & phần thưởng".into()),
                ("p", "Hoàn thành <g>28 ải</g> trong <y>30 phút</y> để nhận kinh nghiệm tăng dần theo từng ải và cơ hội mở ải ẩn.".into()),
            ],
        },
        LookupEntry {
            id: "hd_sat_thu".into(),
            cat_id: "hd".into(),
            lich_id: "sat_thu".into(),
            title: "Nhiệm vụ Sát thủ".into(),
            summary: "Nhận lệnh truy sát 160 boss Sát thủ bậc cấp 20–90.".into(),
            keywords: "sat thu gian nhiep thi tran boss sat thu".into(),
            details: vec![
                ("Thời gian".into(), "Cả ngày (làm mới lúc 00:00).".into()),
                ("NPC".into(), "Nhiếp Thí Trần.".into()),
                ("Điều kiện".into(), "Đúng bậc cấp (20, 30, 40, 50, 60, 70, 80, 90).".into()),
                ("Lượt ngày".into(), "Tối đa 8 nhiệm vụ mỗi ngày.".into()),
                ("Phần thưởng".into(), "Sát Thủ Giản (dùng ghép/tham gia Vượt Ải) và đồ rơi từ boss.".into()),
            ],
            blocks: vec![
                ("h", "Quy tắc thực hiện".into()),
                ("p", "Gặp <y>Nhiếp Thí Trần</y> chọn bậc sát thủ đúng đẳng cấp hiện tại. Mỗi ngày hoàn thành tối đa <g>8 lượt</g>.".into()),
                ("p", "5 Sát Thủ Lệnh cùng cấp có thể hợp thành 1 <y>Sát Thủ Giản</y> theo quy tắc ngũ hành.".into()),
            ],
        },
        LookupEntry {
            id: "hd_da_tau".into(),
            cat_id: "hd".into(),
            lich_id: "da_tau".into(),
            title: "Nhiệm vụ Dã Tẩu".into(),
            summary: "Chuỗi nhiệm vụ hằng ngày 40 lượt: mua/tìm vật phẩm, đồ chí, tăng kinh nghiệm.".into(),
            keywords: "da tau tasklink chuoi nhiem vu thuong".into(),
            details: vec![
                ("Thời gian".into(), "Cả ngày (làm mới lúc 00:00).".into()),
                ("NPC".into(), "Dã Tẩu (các thành thị và tân thủ thôn).".into()),
                ("Lượt ngày".into(), "Tối đa 40 nhiệm vụ mỗi ngày.".into()),
                ("Phần thưởng".into(), "Kinh nghiệm, ngân lượng, vật phẩm hoặc cơ hội hủy nhiệm vụ.".into()),
            ],
            blocks: vec![
                ("h", "Các loại nhiệm vụ Dã Tẩu".into()),
                ("li", "Mua / tìm trang bị đúng thuộc tính hoặc đẳng cấp.".into()),
                ("li", "Thu thập Địa đồ chí / mảnh Sơn Hà Xã Tắc tại bãi luyện công.".into()),
                ("li", "Nâng cấp kinh nghiệm hoặc danh vọng/phúc duyên.".into()),
            ],
        },
        // --- Rơi đồ từ quái ---
        LookupEntry {
            id: "roi_sat_thu".into(),
            cat_id: "roi".into(),
            lich_id: String::new(),
            title: "Boss Sát thủ (cấp 20–90)".into(),
            summary: "160 boss Sát thủ phân theo 8 bậc cấp tại các động và dã ngoại.".into(),
            keywords: "roi do boss sat thu bosstask killer".into(),
            details: vec![],
            blocks: vec![
                ("h", "Rơi đồ theo bậc cấp".into()),
                ("p", "Tiêu diệt đúng mục tiêu do Nhiếp Thí Trần giao sẽ nhận <g>Sát Thủ Giản</g> và đồ rơi theo bảng <y>bosstask_lev20..90.ini</y>.".into()),
            ],
        },
        LookupEntry {
            id: "roi_boss_hk".into(),
            cat_id: "roi".into(),
            lich_id: String::new(),
            title: "Boss Hoàng Kim".into(),
            summary: "Trang bị xanh 6 dòng, Thủy Tinh, bí kíp 9x, đồ HKMP.".into(),
            keywords: "roi do boss hoang kim hkmp bi kip thuy tinh".into(),
            details: vec![],
            blocks: vec![
                ("h", "Nhóm phần thưởng chính".into()),
                ("li", "Trang bị xanh nhiều dòng thuộc tính (phù hợp cấp độ SHXT).".into()),
                ("li", "Thủy Tinh (Lam, Tử, Lục), Tinh Hồng Bảo Thạch.".into()),
                ("li", "Bí kíp kỹ năng 9x các môn phái.".into()),
                ("li", "Trang bị <y>Hoàng Kim Môn Phái (HKMP)</y>.".into()),
            ],
        },
        LookupEntry {
            id: "roi_quai_bai".into(),
            cat_id: "roi".into(),
            lich_id: String::new(),
            title: "Quái thường, Tinh anh & Thủ lĩnh".into(),
            summary: "Cơ chế rơi trang bị xanh, thuốc, ngân lượng và chỉ số May mắn.".into(),
            keywords: "roi do quai thuong tinh anh thu linh may man".into(),
            details: vec![],
            blocks: vec![
                ("h", "Cấp độ quái & may mắn".into()),
                ("li", "<g>Quái thường</g>: rơi ngân lượng, thuốc, trang bị trắng/xanh cơ bản.".into()),
                ("li", "<c>Tinh anh (tên xanh)</c>: tỷ lệ rơi trang bị nhiều dòng cao hơn quái thường.".into()),
                ("li", "<y>Thủ lĩnh (tên vàng)</y>: tỷ lệ rơi đồ giá trị cao theo cấp bản đồ.".into()),
                ("p", "Thuộc tính <g>May mắn</g> trên trang bị hoặc vật phẩm hỗ trợ làm tăng chất lượng dòng ma pháp khi rơi.".into()),
            ],
        },
        // --- Vật phẩm SHXT ---
        LookupEntry {
            id: "vat_sat_thu_gian".into(),
            cat_id: "vat".into(),
            lich_id: String::new(),
            title: "Sát Thủ Giản".into(),
            summary: "Vật phẩm nhiệm vụ dùng báo danh Vượt Ải (Thách thức thời gian).".into(),
            keywords: "sat thu gian vuot ai nhiep thi tran".into(),
            details: vec![],
            blocks: vec![
                ("p", "Nhận từ việc hoàn thành nhiệm vụ <y>Sát thủ</y> hoặc hợp thành từ 5 Sát Thủ Lệnh cùng cấp tại Nhiếp Thí Trần.".into()),
                ("li", "Khu Sơ cấp (50–89): cần Sát Thủ Giản dưới cấp 90.".into()),
                ("li", "Khu Cao cấp (90+): cần Sát Thủ Giản cấp 90.".into()),
            ],
        },
        LookupEntry {
            id: "vat_lenh_bai_pld".into(),
            cat_id: "vat".into(),
            lich_id: String::new(),
            title: "Lệnh bài Phong Lăng Độ & Mật đồ thần bí".into(),
            summary: "Vé lên thuyền vượt sông sang bờ Bắc Phong Lăng Độ.".into(),
            keywords: "lenh bai phong lang do mat do than bi".into(),
            details: vec![],
            blocks: vec![
                ("p", "Tại <y>Thuyền Phu</y> (bờ Nam Phong Lăng Độ), giao <g>1 Lệnh bài Phong Lăng Độ</g> hoặc <g>200 Mật đồ thần bí</g> để lên thuyền vào giờ chẵn.".into()),
            ],
        },
        LookupEntry {
            id: "vat_thuy_tinh".into(),
            cat_id: "vat".into(),
            lich_id: String::new(),
            title: "Thủy Tinh & Tinh Hồng Bảo Thạch".into(),
            summary: "Nguyên liệu quý dùng cho nâng cấp/khảm nạm đồ tím chuẩn SHXT.".into(),
            keywords: "lam tu luc thuy tinh tinh hong bao thach do tim kham nam".into(),
            details: vec![],
            blocks: vec![
                ("li", "<y>Lam Thủy Tinh</y>, <y>Tử Thủy Tinh</y>, <y>Lục Thủy Tinh</y>: dùng tẩy luyện hoặc khảm nạm trang bị tím (6 khe).".into()),
                ("li", "<c>Tinh Hồng Bảo Thạch</c>: nguyên liệu đặc biệt rơi từ hoạt động và boss.".into()),
            ],
        },
        LookupEntry {
            id: "vat_mat_tich".into(),
            cat_id: "vat".into(),
            lich_id: String::new(),
            title: "Bí kíp 9x, Võ Lâm Mật Tịch & Tẩy Tủy Kinh".into(),
            summary: "Sách võ công và sách cộng điểm tiềm năng/kỹ năng SHXT.".into(),
            keywords: "bi kip 9x vo lam mat tich tay tuy kinh".into(),
            details: vec![],
            blocks: vec![
                ("li", "<g>Bí kíp 9x</g>: học tuyệt kỹ trấn phái cấp 90 (phạm vi SHXT giới hạn tối đa kỹ năng 9x).".into()),
                ("li", "<y>Võ Lâm Mật Tịch</y>: tăng điểm kỹ năng theo giới hạn nhân vật.".into()),
                ("li", "<y>Tẩy Tủy Kinh</y>: tăng điểm tiềm năng theo giới hạn nhân vật.".into()),
            ],
        },
        LookupEntry {
            id: "vat_tien_thao_lo".into(),
            cat_id: "vat".into(),
            lich_id: String::new(),
            title: "Tiên Thảo Lộ & Thổ Địa Phù".into(),
            summary: "Vật phẩm tiêu hao luyện công hằng ngày.".into(),
            keywords: "tien thao lo tho dia phu kinh nghiem ve thanh".into(),
            details: vec![],
            blocks: vec![
                ("li", "<g>Tiên Thảo Lộ</g>: tăng kinh nghiệm nhận được khi luyện công trong thời gian hiệu lực.".into()),
                ("li", "<y>Thổ Địa Phù</y>: quay về điểm hồi sinh thành thị (bị khóa trong thuyền Phong Lăng Độ và một số bản đồ đặc thù).".into()),
            ],
        },
        // --- Chỉ số & thuộc tính ---
        LookupEntry {
            id: "cs_ngu_hanh".into(),
            cat_id: "chiso".into(),
            lich_id: String::new(),
            title: "Ngũ hành tương sinh – tương khắc".into(),
            summary: "Quy luật Kim – Mộc – Thủy – Hỏa – Thổ kích dòng ẩn trang bị.".into(),
            keywords: "ngu hanh tuong sinh tuong khac kich dong an".into(),
            details: vec![],
            blocks: vec![
                ("h", "Vòng tương sinh".into()),
                ("p", "<y>Kim</y> sinh <g>Thủy</g> → <g>Thủy</g> sinh <g>Mộc</g> → <g>Mộc</g> sinh <c>Hỏa</c> → <c>Hỏa</c> sinh <y>Thổ</y> → <y>Thổ</y> sinh <y>Kim</y>.".into()),
                ("h", "Vòng tương khắc".into()),
                ("p", "Kim khắc Mộc · Mộc khắc Thổ · Thổ khắc Thủy · Thủy khắc Hỏa · Hỏa khắc Kim.".into()),
                ("h", "Kích dòng ẩn trang bị".into()),
                ("p", "Mỗi ô trang bị được kích hoạt bởi <y>2 ô liên kết</y> có hệ tương sinh ra hệ của nó (hoặc hệ nhân vật sinh ra hệ món đồ giúp kích thêm 1 dòng ẩn). Xem trực quan ở tab <g>Ngũ hành</g>.".into()),
            ],
        },
        LookupEntry {
            id: "cs_khang_doc".into(),
            cat_id: "chiso".into(),
            lich_id: String::new(),
            title: "Kháng tối đa & cơ chế độc sát".into(),
            summary: "Giới hạn 5 loại kháng và cách cộng dồn 2 luồng độc.".into(),
            keywords: "khang bang loi hoa doc vat ly doc sat mix poison".into(),
            details: vec![],
            blocks: vec![
                ("li", "Các kháng gồm: Phòng thủ vật lý, Kháng băng, Kháng lôi, Kháng hỏa, Kháng độc.".into()),
                ("li", "Độc sát ngoại công và độc sát nội công được trộn theo công thức <y>MixPoisonDamage</y> (ưu tiên giá trị mạnh hơn và điều chỉnh thời gian tác dụng).".into()),
                ("li", "Kháng tối đa mặc định <g>75%</g> (có thể tăng thêm bởi thuộc tính giới hạn kháng tối đa trên trang bị/kỹ năng).".into()),
            ],
        },
        LookupEntry {
            id: "cs_pk".into(),
            cat_id: "chiso".into(),
            lich_id: String::new(),
            title: "Chế độ PK & điểm PK (0–10)".into(),
            summary: "Luyện công, Chiến đấu, Đồ sát, Cừu sát theo logic gốc server.".into(),
            keywords: "pk luyen cong chien dau do sat cuu sat diem pk".into(),
            details: vec![],
            blocks: vec![
                ("li", "<g>Luyện công</g>: không chủ động tấn công người khác (trừ khi bị cừu sát/đồ sát hợp lệ).".into()),
                ("li", "<y>Chiến đấu</y>: giao chiến với người chơi khác cũng bật cờ Chiến đấu hoặc khác phe chiến trường.".into()),
                ("li", "<c>Đồ sát</c>: tấn công cả người đang Luyện công; hạ sát người Luyện công tăng điểm PK (tối đa 10).".into()),
                ("p", "Người có điểm PK cao khi tử vong bị phạt nặng theo <y>PKPunish.txt</y> (trừ kinh nghiệm, tiền hoặc rơi trang bị).".into()),
            ],
        },
    ];

    LookupCatalog { cats, entries }
}

fn build_lookup_catalog(root: &DataRoot, _map_names: Option<&MapNames>) -> LookupCatalog {
    let mut catalog = build_fallback_lookup();
    let killer_tiers = build_killer_tiers_summary(root);
    if !killer_tiers.is_empty() {
        if let Some(entry) = catalog.entries.iter_mut().find(|e| e.id == "roi_sat_thu") {
            entry.blocks.push(("h", "Danh sách 8 bậc từ killer.txt".into()));
            for line in killer_tiers {
                entry.blocks.push(("li", line));
            }
        }
    }
    catalog
}

fn format_lookup_response(catalog: &LookupCatalog) -> String {
    let mut out = String::new();
    for cat in &catalog.cats {
        out.push_str(&format!(
            "act_cat {}|{}\n",
            sanitize(&cat.id),
            sanitize(&cat.name)
        ));
    }
    for e in &catalog.entries {
        out.push_str(&format!(
            "act_entry {}|{}|{}|{}|{}|{}\n",
            sanitize(&e.id),
            sanitize(&e.cat_id),
            sanitize(&e.lich_id),
            sanitize(&e.title),
            sanitize(&e.summary),
            sanitize(&e.keywords),
        ));
        for (k, v) in &e.details {
            out.push_str(&format!(
                "act_detail {}|{}|{}\n",
                sanitize(&e.id),
                sanitize(k),
                sanitize(v),
            ));
        }
        for (kind, text) in &e.blocks {
            out.push_str(&format!(
                "act_block {}|{}|{}\n",
                sanitize(&e.id),
                kind,
                sanitize(text),
            ));
        }
    }
    out.push_str("act_lookup_end\nok activity_lookup\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms_vn(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
        // Howard Hinnant's `days_from_civil` inverse for tests.
        let y = year as i64 - if month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = (y - era * 400) as u32;
        let mp = if month > 2 { month - 3 } else { month + 9 };
        let doy = (153 * mp + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + (doe as i64) - 719_468;
        days * DAY_MS + (hour as i64) * 3_600_000 + (minute as i64) * MIN_MS - VN_TZ_OFFSET_MS
    }

    #[test]
    fn civil_date_roundtrip_vn_timezone() {
        let now = ms_vn(2026, 12, 29, 16, 50);
        let d = vn_civil_from_ms(now);
        assert_eq!((d.year, d.month, d.day, d.hour, d.minute), (2026, 12, 29, 16, 50));
        assert_eq!(d.weekday, 2); // Thứ Ba
        assert_eq!(yymmdd(d), 261229);
        assert_eq!(yyyymmdd(d), 20261229);
    }

    #[test]
    fn tong_kim_window_active_and_upcoming() {
        let active = compute_daily_window(ms_vn(2026, 12, 29, 16, 55), &TONG_KIM_TIMES, 35);
        assert_eq!(active.status, "active");
        assert_eq!(active.start_ms, ms_vn(2026, 12, 29, 16, 50));
        assert_eq!(active.end_ms, ms_vn(2026, 12, 29, 17, 25));
        assert_eq!(active.next_ms, ms_vn(2026, 12, 29, 22, 0));

        let upcoming = compute_daily_window(ms_vn(2026, 12, 29, 22, 40), &TONG_KIM_TIMES, 35);
        assert_eq!(upcoming.status, "upcoming");
        assert_eq!(upcoming.next_ms, ms_vn(2026, 12, 30, 10, 50));
    }

    #[test]
    fn phong_lang_do_even_hours_schedule() {
        let times = even_hour_times();
        assert_eq!(times.len(), 12);
        let win = compute_daily_window(ms_vn(2026, 12, 29, 17, 0), &times, PLD_DURATION_MIN);
        assert_eq!(win.status, "upcoming");
        assert_eq!(win.next_ms, ms_vn(2026, 12, 29, 18, 0));

        let active = compute_daily_window(ms_vn(2026, 12, 29, 18, 12), &times, PLD_DURATION_MIN);
        assert_eq!(active.status, "active");
        assert_eq!(active.end_ms, ms_vn(2026, 12, 29, 18, 39));
    }

    #[test]
    fn daily_counts_read_real_task_ids_and_reset_next_day() {
        let today = vn_civil_from_ms(ms_vn(2026, 12, 29, 16, 50));
        let mut tasks = HashMap::new();
        // Vượt Ải: hôm nay còn 1/2 -> đã làm 1/2.
        tasks.insert(TASK_COT_DATE, 261229);
        tasks.insert(TASK_COT_REMAIN, 1);
        // Sát thủ: hôm nay 5/8 + đang nhận mục tiêu.
        tasks.insert(TASK_KILLER_DATE, 261229);
        tasks.insert(TASK_KILLER_COUNT, 5);
        tasks.insert(TASK_KILLER_ACTIVE, 42);
        // Dã Tẩu: hôm nay 23/40.
        tasks.insert(TASK_DATAU_DATE, 261229);
        tasks.insert(TASK_DATAU_COUNT, 23);

        let rows = compute_daily_rows(&tasks, today, "1 phòng đang báo danh".into());
        assert_eq!(rows[0].done, 1);
        assert_eq!(rows[0].max, 2);
        assert_eq!(rows[0].note, "1 phòng đang báo danh");
        assert_eq!(rows[1].done, 5);
        assert_eq!(rows[1].max, 8);
        assert!(!rows[1].note.is_empty());
        assert_eq!(rows[2].done, 23);
        assert_eq!(rows[2].max, 40);

        // Sang ngày mới -> reset về 0.
        let tomorrow = vn_civil_from_ms(ms_vn(2026, 12, 30, 0, 5));
        let reset = compute_daily_rows(&tasks, tomorrow, String::new());
        assert_eq!((reset[0].done, reset[1].done, reset[2].done), (0, 0, 0));
    }

    #[test]
    fn lookup_contains_only_shxt_content() {
        let cat = build_fallback_lookup();
        let text = format_lookup_response(&cat).to_lowercase();
        for forbidden in [
            "bạch kim",
            "kỹ năng 120",
            "phi phong",
            "chuyển sinh",
            "trùng sinh",
            "bạn đồng hành",
            "săn nhím",
            "phú quý cẩm hạp",
            "phong hỏa liên thành",
        ] {
            assert!(!text.contains(forbidden), "lookup leaked post-SHXT/idle term: {forbidden}");
        }
        assert_eq!(cat.cats.len(), 4);
    }

    #[test]
    fn alive_boss_hk_filters_template_range_and_hp() {
        let names = MapNames::default();
        let npcs = [
            (341, 100, 100, 100, "Thỏ trắng"),
            (341, 743, 0, 1000, "Thanh Tuyệt Sư Thái"),
            (341, 744, 500, 1000, "Yến Hiểu Trái"),
        ];
        let found = find_alive_boss_hk(npcs, &names);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("Yến Hiểu Trái") && found[0].contains("50%"));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn lookup_reads_killer_txt_and_droprates_from_server_data() {
        let root = DataRoot::open("../../data/server").expect("open data/server");
        let cat = build_lookup_catalog(&root, None);
        let entry = cat.entries.iter().find(|e| e.id == "roi_sat_thu").expect("roi_sat_thu");
        assert!(
            entry.blocks.iter().any(|(_, t)| t.contains("Bậc cấp 90")),
            "expected killer.txt tier 90 summary"
        );
    }
}
