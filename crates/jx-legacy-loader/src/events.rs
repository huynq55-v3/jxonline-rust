//! Legacy JX `.txt`/`.ini` loaders for `jx-events` (`MapList.ini`, `TimerTask.txt`,
//! `missions.txt`, `systemtimetask.txt`).

use std::collections::HashMap;

use jx_data::DataRoot;
use jx_events::battle::normalize_jx_path;
use jx_events::mission::{MissionManager, SystemTimeTask};

/// Loads `<world_id>_MapInfo` paths from `\settings\MapList.ini` `[List]`, mirroring
/// `KSubWorld::LoadMap` (`KSubWorld.c:2031`) and `LuaGetMapInfoFile` (`0x08119ae0`).
pub fn load_map_info_files(root: &DataRoot) -> HashMap<i32, String> {
    let mut out = HashMap::new();
    let Ok(text) = root.read_text(r"\settings\MapList.ini") else {
        return out;
    };
    let mut in_list = false;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            in_list = sec.trim().eq_ignore_ascii_case("list");
            continue;
        }
        if !in_list {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let lower = k.trim().to_ascii_lowercase();
        if let Some(id_str) = lower.strip_suffix("_mapinfo") {
            if let Ok(world_id) = id_str.trim().parse::<i32>() {
                let norm = normalize_jx_path(v);
                if !norm.is_empty() {
                    out.insert(world_id, norm);
                }
            }
        }
    }
    out
}

/// Parses a two-column tab-separated file (`ID\tSCRIPT`), handling UTF-8 BOM or GBK bytes.
pub fn load_id_script_table(root: &mut DataRoot, vpath: &str) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let Ok(bytes) = root.read(vpath) else {
        return out;
    };
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    for line in text.lines().skip(1) {
        let mut cols = line.split('\t');
        let Some(id_s) = cols.next().map(str::trim) else {
            continue;
        };
        let Some(script_raw) = cols.next() else {
            continue;
        };
        let script_s = script_raw
            .split_once("--")
            .map(|(head, _)| head)
            .unwrap_or(script_raw)
            .trim();
        let Ok(id) = id_s.parse::<u32>() else {
            continue;
        };
        if !script_s.is_empty() {
            out.insert(id, script_s.replace('/', "\\"));
        }
    }
    out
}

/// Parses `\settings\systemtimetask.txt` (`HOUR\tMIN\tSCRIPT\t...`).
pub fn load_system_time_tasks(root: &mut DataRoot) -> Vec<SystemTimeTask> {
    let mut out = Vec::new();
    let Ok(bytes) = root.read(r"\settings\systemtimetask.txt") else {
        return out;
    };
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    for line in text.lines().skip(1) {
        let mut cols = line.split('\t');
        let Some(hour_s) = cols.next().map(str::trim) else {
            continue;
        };
        let Some(min_s) = cols.next().map(str::trim) else {
            continue;
        };
        let Some(script_raw) = cols.next() else {
            continue;
        };
        let script_s = script_raw
            .split_once("--")
            .map(|(head, _)| head)
            .unwrap_or(script_raw)
            .trim();
        let (Ok(hour), Ok(min)) = (hour_s.parse::<u8>(), min_s.parse::<u8>()) else {
            continue;
        };
        if hour < 24 && min < 60 && !script_s.is_empty() {
            out.push(SystemTimeTask {
                hour,
                min,
                script: script_s.replace('/', "\\"),
            });
        }
    }
    out
}

pub fn load_mission_manager(root: &mut DataRoot) -> MissionManager {
    MissionManager::from_parts(
        load_id_script_table(root, r"\settings\TimerTask.txt"),
        load_id_script_table(root, r"\settings\task\missions.txt"),
        load_system_time_tasks(root),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn loads_real_timer_task_and_missions_tables() {
        let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
            .join("server");
        if !root_dir.exists() {
            return;
        }
        let mut root = DataRoot::open(&root_dir).expect("open data/server");
        let mgr = load_mission_manager(&mut root);
        assert!(mgr.timer_scripts.contains_key(&1));
        assert!(mgr.timer_scripts.contains_key(&20));
        assert!(mgr.mission_scripts.contains_key(&1));
        assert!(mgr.mission_scripts.contains_key(&10));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn loads_real_system_time_tasks_for_fengling() {
        let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
            .join("server");
        if !root_dir.exists() {
            return;
        }
        let mut root = DataRoot::open(&root_dir).expect("open data/server");
        let mgr = load_mission_manager(&mut root);
        let fld_hours: Vec<u8> = mgr
            .system_time_tasks
            .iter()
            .filter(|t| t.script.to_ascii_lowercase().contains("fldmap_boat1.lua"))
            .map(|t| {
                assert_eq!(t.min, 0);
                t.hour
            })
            .collect();
        let mut sorted = fld_hours;
        sorted.sort();
        assert_eq!(sorted, (0..24).collect::<Vec<u8>>());
    }
}
