//! Scenario test for ally buff targeting:
//! - Skill 15 (Bất Động Minh Vương, `SkillStyle=0`, `MisslesForm=3`, missile 76 `DmgRange=10` cells = 320 px):
//!   AoE around caster (`KSkill::CastMissles` `0x081039e0` -> `KMissle::ProcessCollision` `0x0808c950`).
//! - Skill 124 (Đả Cẩu Trận, `SkillStyle=2`, `AttackRadius=180` px):
//!   single-target only (`KSkill::CastInitiativeSkill` `0x08107a10`), self via `cast 124` or one selected ally via `cast 124 @<id>`.

use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_ally_buffs_15_and_124_reach_in_range_allies_only_717() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut rep = ScenarioReport::new("Ally Buffs 15 (AoE 10 ô) & 124 (đơn mục tiêu @id) (#717/#320/#335)");

    let has_state = |sc: &ScenarioWorld, acct: &str, skill_id: u16| {
        let accounts = sc.world.accounts.lock().unwrap();
        accounts[acct]
            .role
            .as_ref()
            .unwrap()
            .stats
            .skill_states
            .iter()
            .any(|s| s.skill_id == skill_id && s.remaining_frames > 0)
    };

    // 1. Skill 15 (Bất Động Minh Vương): missile 76 DmgRange=10 cells (320 px circle around caster).
    {
        let mut p_caster = PlayerCfg::new("c15", "c15");
        p_caster.faction = "shaolin";
        p_caster.camp = 1;
        p_caster.team_id = 77;
        p_caster.x = 1000;
        p_caster.y = 1000;
        p_caster.skills = vec![(15, 10)];
        sc.spawn_player(p_caster);

        let mut p_in = PlayerCfg::new("ai15", "ai15");
        p_in.camp = 1;
        p_in.team_id = 77;
        p_in.x = 1000 + 300; // <= 10 cells (320 px)
        p_in.y = 1000;
        sc.spawn_player(p_in);

        let mut p_out = PlayerCfg::new("ao15", "ao15");
        p_out.camp = 1;
        p_out.team_id = 77;
        p_out.x = 1000 + 360; // > 10 cells (320 px), even though < AttackRadius 400 px
        p_out.y = 1000;
        sc.spawn_player(p_out);

        let mut p_enemy = PlayerCfg::new("ei15", "ei15");
        p_enemy.camp = 2;
        p_enemy.pk_mode = 1;
        p_enemy.x = 1000 + 120;
        p_enemy.y = 1000;
        sc.spawn_player(p_enemy);

        let out = sc.exec("c15", "cast 15");
        let cast_ok = out.contains("ok cast 15");
        let (s_self, s_in, s_out, s_en) = (
            has_state(&sc, "c15", 15),
            has_state(&sc, "ai15", 15),
            has_state(&sc, "ao15", 15),
            has_state(&sc, "ei15", 15),
        );
        let ok = cast_ok && s_self && s_in && !s_out && !s_en;
        rep.record(
            "15 Bất Động Minh Vương (missile 76 DmgRange=10 ô = 320 px)",
            "self=true, ally_in(300px)=true, ally_out(360px)=false, enemy=false",
            format!("self={s_self}, ally_in={s_in}, ally_out={s_out}, enemy={s_en}"),
            ok,
            out,
        );
    }

    // 2. Skill 124 (Đả Cẩu Trận): SkillStyle=2 (CastInitiativeSkill) — single-target only (180 px).
    {
        let mut p_caster = PlayerCfg::new("c124", "c124");
        p_caster.faction = "gaibang";
        p_caster.camp = 1;
        p_caster.team_id = 77;
        p_caster.x = 1000;
        p_caster.y = 1000;
        p_caster.skills = vec![(124, 10)];
        sc.spawn_player(p_caster);

        let mut p_in = PlayerCfg::new("ai124", "ai124");
        p_in.camp = 1;
        p_in.team_id = 77;
        p_in.x = 1000 + 120;
        p_in.y = 1000;
        let ai_id = sc.spawn_player(p_in);

        let mut p_other = PlayerCfg::new("ab124", "ab124");
        p_other.camp = 1;
        p_other.team_id = 77;
        p_other.x = 1000 + 64; // đứng rất gần nhưng không được chọn
        p_other.y = 1000;
        sc.spawn_player(p_other);

        let mut p_out = PlayerCfg::new("ao124", "ao124");
        p_out.camp = 1;
        p_out.team_id = 77;
        p_out.x = 1000 + 260; // > 180 px
        p_out.y = 1000;
        let ao_id = sc.spawn_player(p_out);

        let mut p_enemy = PlayerCfg::new("ei124", "ei124");
        p_enemy.camp = 2;
        p_enemy.pk_mode = 1;
        p_enemy.x = 1000 + 60;
        p_enemy.y = 1000;
        let en_id = sc.spawn_player(p_enemy);

        // 2a. `cast 124` không chỉ định mục tiêu -> chỉ bản thân nhận, không lan AoE.
        let out_self = sc.exec("c124", "cast 124");
        let ok_self = out_self.contains("ok cast 124")
            && has_state(&sc, "c124", 124)
            && !has_state(&sc, "ai124", 124)
            && !has_state(&sc, "ab124", 124);
        rep.record(
            "124 `cast 124` không mục tiêu -> chỉ áp bản thân (CastInitiativeSkill)",
            "self=true, ai=false, bystander=false",
            format!(
                "self={}, ai={}, bystander={}",
                has_state(&sc, "c124", 124),
                has_state(&sc, "ai124", 124),
                has_state(&sc, "ab124", 124)
            ),
            ok_self,
            out_self,
        );

        // 2b. `cast 124 @<ai_id>` -> chỉ đồng minh được chọn nhận, không lan sang ab124.
        sc.with_role_mut("c124", |r| r.reset_action_timers());
        let out_ally = sc.exec("c124", &format!("cast 124 @{ai_id}"));
        let ok_ally = out_ally.contains("ok cast 124")
            && has_state(&sc, "ai124", 124)
            && !has_state(&sc, "ab124", 124)
            && !has_state(&sc, "ao124", 124)
            && !has_state(&sc, "ei124", 124);
        rep.record(
            "124 `cast 124 @<ally>` -> chỉ đồng minh được chọn trong 180 px nhận",
            "ai=true, bystander=false, out=false, enemy=false",
            format!(
                "ai={}, bystander={}, out={}, enemy={}",
                has_state(&sc, "ai124", 124),
                has_state(&sc, "ab124", 124),
                has_state(&sc, "ao124", 124),
                has_state(&sc, "ei124", 124)
            ),
            ok_ally,
            out_ally,
        );

        // 2c. Quá tầm & kẻ địch bị từ chối.
        sc.with_role_mut("c124", |r| r.reset_action_timers());
        let out_far = sc.exec("c124", &format!("cast 124 @{ao_id}"));
        let out_en = sc.exec("c124", &format!("cast 124 @{en_id}"));
        let ok_rej = out_far.contains("fail too_far") && out_en.contains("fail not_ally");
        rep.record(
            "124 từ chối đồng minh quá 180 px và từ chối kẻ địch",
            "far=fail too_far, enemy=fail not_ally",
            format!("far={:?}, enemy={:?}", out_far.trim(), out_en.trim()),
            ok_rej,
            String::new(),
        );
    }

    println!("{}", rep.to_markdown());
    rep.assert_all_passed();
}
