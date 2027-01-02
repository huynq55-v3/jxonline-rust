//! Translate a declarative route into ordinary player commands.
use jx_simbot::sect::{Action, Plan};

use super::life::Scene;
use super::quest::{script_of, Step, Talker};
use crate::listen::{ActiveDialog, Role};

fn script_matches(path: &str, name: &str) -> bool {
    path.rsplit(['/', '\\'])
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case(name))
}

pub fn matches_any(path: &str, names: &[String]) -> bool {
    names.iter().any(|name| script_matches(path, name))
}

fn count(role: &Role, id: u16) -> i32 {
    role.stats
        .event_items
        .get(&id.to_string())
        .copied()
        .unwrap_or(0)
        .max(
            role.stats
                .bag
                .iter()
                .filter(|i| i.genre == 4 && i.detail == id)
                .map(|i| i32::from(i.count.max(1)))
                .sum(),
        )
}

/// A bot may join only if it is genuinely factionless or already in the planned faction.
pub fn eligible(role: &Role, faction: &str) -> bool {
    role.stats.faction.is_empty() || role.stats.faction == faction
        || (faction == "tianwang" && role.stats.faction == "天王帮")
        || (faction == "kunlun" && matches!(role.stats.faction.as_str(), "昆仑派" | "昆仑"))
}

pub fn next(plan: &Plan, scene: &Scene, role: &Role) -> Step {
    if !eligible(role, &plan.faction) {
        return Step::Stuck(jx_simbot::Reason::TypeOff, "Sai môn phái".into());
    }
    let state = if role.stats.faction.is_empty() {
        None
    } else {
        role.stats.tasks.get(&plan.task).copied()
    };
    if state.is_some_and(|v| v >= 50 * 256) {
        return Step::Done;
    }
    let subtask = role.stats.tasks.get(&14).copied().unwrap_or(0);
    let Some(rule) = plan.select_at(role.stats.level, state, subtask, Some(role.world), |id| {
        count(role, id)
    }) else {
        return Step::Stuck(
            jx_simbot::Reason::UnknownDialog,
            format!("Trạng thái nhiệm vụ {state:?}, bước phụ {subtask}"),
        );
    };
    if plan.faction == "tianwang" && subtask == 5
        && state == Some(40 * 256 + 50)
        && count(role, 148) == 0
        && role.stats.cash < 500
    {
        // Earn the purchase price through normal training before visiting the shop.
        return Step::Hunt(None);
    }
    match &rule.action {
        Action::GotoMap { map, x, y } => {
            // The next rule must observe the new map before proceeding.
            if role.world == *map {
                Step::Stuck(
                    jx_simbot::Reason::UnknownDialog,
                    "Đã tới bản đồ nhưng bước chưa đổi".into(),
                )
            } else {
                Step::GoTo((*map, *x, *y))
            }
        }
        Action::UseObject { script } => {
            let obj = scene
                .world
                .map_objs
                .iter()
                .filter(|o| script_matches(&o.script, script))
                .min_by_key(|o| {
                    (
                        o.world != role.world,
                        (i64::from(o.x) - i64::from(role.x)).abs()
                            + (i64::from(o.y) - i64::from(role.y)).abs(),
                    )
                });
            let Some(obj) = obj else {
                return Step::Stuck(jx_simbot::Reason::NpcNotFound, script.clone());
            };
            if obj.world == role.world
                && crate::combat::scene_dist(role.x, role.y, obj.x, obj.y) <= 400.0
            {
                Step::Cmd(format!("useobj {}", obj.id))
            } else {
                Step::GoTo((obj.world, obj.x, obj.y))
            }
        }
        Action::Buy { goods, count } => Step::Buy(super::shop::Want::Goods {
            goods: *goods,
            count: i32::from(*count),
        }),
        Action::Give { item_detail } => {
            if !matches!(role.dialog, Some(ActiveDialog::GiveItem { .. })) {
                return Step::Stuck(
                    jx_simbot::Reason::UnknownDialog,
                    "Chưa mở hộp giao vật phẩm".into(),
                );
            }
            let Some(item) = role
                .stats
                .bag
                .iter()
                .find(|i| i.genre == 4 && i.detail == *item_detail)
            else {
                return Step::Stuck(
                    jx_simbot::Reason::UnknownDialog,
                    "Thiếu vật phẩm giao".into(),
                );
            };
            Step::Cmd(format!("dlg_give {}", item.uid))
        }
        Action::Choose { callback } => {
            let Some(ActiveDialog::Select { options, .. }) = role.dialog.as_ref() else {
                return Step::Stuck(jx_simbot::Reason::UnknownDialog, "Chưa mở lựa chọn".into());
            };
            let index = options.iter().position(|(label, cb)| {
                if let Some(label_wanted) = callback.strip_prefix("label:") {
                    label.trim() == label_wanted
                } else {
                    cb.trim_start_matches('#')
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .eq_ignore_ascii_case(callback)
                }
            });
            match index {
                Some(i) => Step::Cmd(format!("choose {i}")),
                None => Step::Stuck(jx_simbot::Reason::UnknownDialog, callback.clone()),
            }
        }
        Action::Hunt { map, scripts } => {
            let mut targets = scripts.clone();
            if plan.faction == "tianwang" && *map == 71 && targets.len() == 3 {
                let bits = role.stats.task_temps.get(&10).copied().unwrap_or(0);
                let missing: Vec<_> = targets
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) == 0)
                    .map(|(_, s)| s.clone())
                    .collect();
                if !missing.is_empty() {
                    targets = missing;
                }
            }
            Step::HuntNamed(*map, targets)
        }
        Action::Visit { script, callbacks } => {
            if let Some(dialog) = role.dialog.as_ref() {
                if !script_matches(script_of(dialog), script) {
                    return Step::Cmd("dialog_close".into());
                }
                return match dialog {
                    ActiveDialog::Talk { .. } => Step::Cmd("choose 0".into()),
                    ActiveDialog::Select { options, .. } => {
                        let index = callbacks.iter().find_map(|wanted| {
                            options.iter().position(|(label, cb)| {
                                if let Some(wanted) = wanted.strip_prefix("label:") {
                                    return label.trim() == wanted;
                                }
                                let name =
                                    cb.trim_start_matches('#').split('(').next().unwrap_or("");
                                name.eq_ignore_ascii_case(wanted)
                            })
                        });
                        match index {
                            Some(i) => Step::Cmd(format!("choose {i}")),
                            None => Step::Stuck(
                                jx_simbot::Reason::UnknownDialog,
                                format!(
                                    "Không có lựa chọn cho {script}: {:?}",
                                    options.iter().map(|(_, cb)| cb).collect::<Vec<_>>()
                                ),
                            ),
                        }
                    }
                    _ => Step::Cmd("dialog_close".into()),
                };
            }
            let npcs = scene
                .npcs
                .iter()
                .filter(|n| n.kind == 3 && script_matches(&n.script, script))
                .map(|n| Talker {
                    id: n.id,
                    place: (n.world, n.x, n.y),
                })
                .collect();
            Step::Visit(npcs)
        }
    }
}
