//! Declarative bot routes. Quest state and rewards remain owned by the game scripts.
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub faction: String,
    #[serde(default = "default_task")]
    pub task: i32,
    pub steps: Vec<Rule>,
}

fn default_task() -> i32 {
    3
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Exact quest task value, or null for a character without a faction.
    pub state: Option<i32>,
    pub min_level: u16,
    pub subtask: Option<i32>,
    pub not_map: Option<i32>,
    #[serde(default)]
    pub has: Vec<(u16, u16)>,
    #[serde(default)]
    pub lacks: Vec<(u16, u16)>,
    pub action: Action,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    #[serde(rename = "goto_npc", alias = "visit")]
    Visit {
        script: String,
        #[serde(default, rename = "choose", alias = "callbacks")]
        callbacks: Vec<String>,
    },
    Choose {
        callback: String,
    },
    GotoMap {
        map: i32,
        x: i32,
        y: i32,
    },
    UseObject {
        script: String,
    },
    Buy {
        goods: usize,
        count: u16,
    },
    Give {
        item_detail: u16,
    },
    #[serde(rename = "kill_until_item", alias = "hunt")]
    Hunt {
        map: i32,
        scripts: Vec<String>,
    },
}

impl Plan {
    pub fn parse(text: &str) -> Result<Self, String> {
        let plan: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if plan.faction.is_empty() || plan.steps.is_empty() {
            return Err("Thiếu môn phái hoặc bước nhiệm vụ".into());
        }
        for rule in &plan.steps {
            if rule.min_level == 0 || rule.min_level > 90 {
                return Err("Cấp nhiệm vụ phải trong 1–90".into());
            }
            match &rule.action {
                Action::Visit { script, .. } if !script.ends_with(".lua") => {
                    return Err(format!("Tên script không hợp lệ: {script}"))
                }
                Action::UseObject { script } if !script.ends_with(".lua") => {
                    return Err(format!("Tên script vật thể không hợp lệ: {script}"))
                }
                Action::GotoMap { map, .. } if *map <= 0 => {
                    return Err("Bản đồ không hợp lệ".into())
                }
                Action::Buy { count, .. } if *count == 0 => {
                    return Err("Số lượng mua phải lớn hơn 0".into())
                }
                Action::Hunt { map, scripts } if *map <= 0 || scripts.is_empty() => {
                    return Err("Thiếu bản đồ hoặc quái nhiệm vụ".into())
                }
                _ => {}
            }
        }
        Ok(plan)
    }

    /// Rules are ordered so that specific item requirements take precedence.
    pub fn select(
        &self,
        level: i32,
        state: Option<i32>,
        subtask: i32,
        count: impl Fn(u16) -> i32,
    ) -> Option<&Rule> {
        self.select_at(level, state, subtask, None, count)
    }

    pub fn select_at(
        &self,
        level: i32,
        state: Option<i32>,
        subtask: i32,
        map: Option<i32>,
        count: impl Fn(u16) -> i32,
    ) -> Option<&Rule> {
        self.steps.iter().find(|r| {
            r.not_map.is_none_or(|m| Some(m) != map)
                && r.state == state
                && level >= i32::from(r.min_level)
                && r.subtask.is_none_or(|v| v == subtask)
                && r.has.iter().all(|&(id, n)| count(id) >= i32::from(n))
                && r.lacks.iter().all(|&(id, n)| count(id) < i32::from(n))
        })
    }
}

pub fn kunlun() -> Result<Plan, String> {
    Plan::parse(include_str!("../quests/kunlun-10-40.json"))
}

pub fn tianwang() -> Result<Plan, String> {
    Plan::parse(include_str!("../quests/tianwang-10-40.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_routes() {
        assert!(Plan::parse(r#"{"faction":"x","steps":[]}"#).is_err());
        assert!(Plan::parse(r#"{"faction":"x","steps":[{"state":1,"min_level":0,"action":{"kind":"hunt","map":1,"scripts":["x"]}}]}"#).is_err());
        assert!(Plan::parse("not json").is_err());
    }

    #[test]
    fn actions_and_map_guards_are_validated() {
        let route = r#"{"faction":"test","steps":[{"state":1,"min_level":1,"not_map":2,"action":{"kind":"goto_map","map":2,"x":10,"y":20}}]}"#;
        let plan = Plan::parse(route).unwrap();
        assert!(plan.select_at(1, Some(1), 0, Some(1), |_| 0).is_some());
        assert!(plan.select_at(1, Some(1), 0, Some(2), |_| 0).is_none());
        for action in [
            r#"{"kind":"choose","callback":"yes"}"#,
            r#"{"kind":"use_object","script":"object.lua"}"#,
            r#"{"kind":"buy","goods":1,"count":1}"#,
            r#"{"kind":"give","item_detail":12}"#,
        ] {
            let json = format!(
                r#"{{"faction":"test","steps":[{{"state":1,"min_level":1,"action":{action}}}]}}"#
            );
            assert!(Plan::parse(&json).is_ok());
        }
    }

    #[test]
    fn routes_use_real_state_and_inventory() {
        let plan = tianwang().unwrap();
        assert!(matches!(
            plan.select(10, None, 0, |_| 0).unwrap().action,
            Action::Visit { .. }
        ));
        assert!(plan.select(9, None, 0, |_| 0).is_none());
        assert!(matches!(
            plan.select(10, Some(2580), 0, |_| 0).unwrap().action,
            Action::Hunt { map: 65, .. }
        ));
        assert!(matches!(
            plan.select(10, Some(2580), 0, |id| if id == 91 { 3 } else { 0 })
                .unwrap()
                .action,
            Action::Visit { .. }
        ));
        assert!(plan.select(50, Some(50 * 256), 0, |_| 0).is_none());
    }

    #[test]
    fn kunlun_route_uses_real_state_and_inventory() {
        let plan = kunlun().unwrap();
        assert_eq!(plan.faction, "kunlun");
        assert_eq!(plan.task, 9);
        assert!(matches!(
            plan.select(10, None, 0, |_| 0).unwrap().action,
            Action::Visit { ref script, .. } if script == "ba_lang_chuc_nang_con_lon_ho_phap.lua"
        ));
        assert!(plan.select(9, None, 0, |_| 0).is_none());
        assert!(matches!(
            plan.select(10, Some(10 * 256 + 10), 0, |_| 0).unwrap().action,
            Action::Hunt { map: 140, .. }
        ));
        assert!(matches!(
            plan.select(10, Some(10 * 256 + 10), 0, |id| i32::from((112..=116).contains(&id)))
                .unwrap()
                .action,
            Action::Visit { ref script, .. } if script == "lo_nhan_tieu_han.lua"
        ));
        assert!(matches!(
            plan.select(30, Some(30 * 256 + 10), 0, |id| if id == 111 { 2 } else { 0 })
                .unwrap()
                .action,
            Action::Hunt { map: 145, .. }
        ));
        assert!(matches!(
            plan.select(30, Some(30 * 256 + 10), 0, |id| if id == 111 { 3 } else { 0 })
                .unwrap()
                .action,
            Action::Visit { ref script, .. } if script == "lo_nhan_chu_khuyet.lua"
        ));
        assert!(matches!(
            plan.select(40, Some(40 * 256 + 20), 0, |id| if id == 212 { 1 } else { 0 })
                .unwrap()
                .action,
            Action::UseObject { ref script } if script == "kiem_thap_kll40_bao_tuong.lua"
        ));
        assert!(matches!(
            plan.select(40, Some(40 * 256 + 20), 0, |id| if id == 9 { 1 } else { 0 })
                .unwrap()
                .action,
            Action::Visit { ref script, .. } if script == "lo_nhan_thanh_lien_tu.lua"
        ));
        assert!(plan.select(50, Some(50 * 256), 0, |_| 0).is_none());
    }
}
