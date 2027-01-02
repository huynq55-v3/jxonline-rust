//! Evaluates skill `LvlSetScript` (`GetSkillLevelData(setting, data, level)`) via Lua 5.4.

use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::{LazyLock, Mutex};

use jx_lua::vm::{MiniLua, LUA_TNUMBER, LUA_TSTRING};
use jx_lua::ScriptSource;

/// Evaluates a skill's `LvlSetScript` (`GetSkillLevelData(setting, data, level)`) from `ScriptSource`,
/// returning a map of `setting_name -> (v1, v2, v3)` for the requested skill level.
pub fn eval_skill_script_attribs<S: ScriptSource + ?Sized>(
    root: &S,
    script_vpath: &str,
    settings: &[(String, String)],
    level: i32,
) -> HashMap<String, (i32, i32, i32)> {
    eval_skill_script_attribs_ordered(root, script_vpath, settings, level)
        .into_iter()
        .collect()
}

/// Evaluates `GetSkillLevelData` preserving the exact `LvlSetting1..N` declaration order.
pub fn eval_skill_script_attribs_ordered<S: ScriptSource + ?Sized>(
    root: &S,
    script_vpath: &str,
    settings: &[(String, String)],
    level: i32,
) -> Vec<(String, (i32, i32, i32))> {
    type Known = HashMap<(u64, String, Vec<(String, String)>, i32), Vec<(String, (i32, i32, i32))>>;
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

    let lv = level.max(1);
    let script = script_vpath.trim();
    if script.is_empty() || settings.is_empty() {
        return Vec::new();
    }
    let key = (root.cache_scope(), script.to_string(), settings.to_vec(), lv);
    if let Some(found) = KNOWN.lock().expect("skill attributes").get(&key) {
        return found.clone();
    }
    let out = run_skill_script(root, script, settings, lv);
    KNOWN
        .lock()
        .expect("skill attributes")
        .insert(key, out.clone());
    out
}

fn run_skill_script<S: ScriptSource + ?Sized>(
    root: &S,
    trimmed: &str,
    settings: &[(String, String)],
    lv: i32,
) -> Vec<(String, (i32, i32, i32))> {
    let mut out = Vec::new();
    let rel = trimmed.trim_start_matches(['\\', '/']).replace('\\', "/");
    let Some(code) = root.read_script(trimmed) else {
        return out;
    };
    let Some(st) = MiniLua::new() else {
        return out;
    };
    if st.exec_chunk(&rel, &code).is_err() {
        return out;
    }
    for (setting, data) in settings {
        let s_name = setting.trim();
        if s_name.is_empty() {
            continue;
        }
        if let Some(vals) = call_get_skill_level_data(&st, s_name, data.trim(), lv) {
            out.push((s_name.to_ascii_lowercase(), vals));
        }
    }
    out
}

fn call_get_skill_level_data(
    st: &MiniLua,
    setting: &str,
    data: &str,
    level: i32,
) -> Option<(i32, i32, i32)> {
    let cfn = CStr::from_bytes_with_nul(b"GetSkillLevelData\0").ok()?;
    if !st.push_global_fn(cfn) {
        return None;
    }
    st.push_str(setting);
    st.push_str(data);
    st.push_int(level as i64);
    if !st.call_one(3) {
        return None;
    }
    match st.top_type() {
        LUA_TNUMBER => st.pop_int().map(|v| (v as i32, 0, 0)),
        LUA_TSTRING => st.pop_str().and_then(|s| parse_skill_level_triple(&s)),
        _ => {
            st.pop_one();
            None
        }
    }
}

fn parse_skill_level_triple(raw: &str) -> Option<(i32, i32, i32)> {
    let clean = raw.trim().trim_matches('"');
    if clean.is_empty() {
        return None;
    }
    let mut parts = clean.split(',');
    let v1 = parts.next()?.trim().parse::<i32>().ok()?;
    let v2 = parts
        .next()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0);
    let v3 = parts
        .next()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0);
    Some((v1, v2, v3))
}

#[cfg(test)]
mod tests {
    use super::parse_skill_level_triple;

    #[test]
    fn parse_skill_level_triple_defaults_missing_fields_to_zero() {
        assert_eq!(parse_skill_level_triple("50"), Some((50, 0, 0)));
        assert_eq!(parse_skill_level_triple("50,18"), Some((50, 18, 0)));
        assert_eq!(parse_skill_level_triple("\"50,18,6\""), Some((50, 18, 6)));
    }
}
