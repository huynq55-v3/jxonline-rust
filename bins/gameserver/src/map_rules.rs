//! Rules that hold only on some maps. The pack lists them in `map_rules.txt`.

use std::collections::HashMap;

use jx_data::{DataRoot, TabFile};

use crate::player::CharacterStats;

const MAP_RULES: &str = r"\settings\map_rules.txt";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct MapRule {
    /// A character that comes back into the game here cannot make or join a team.
    no_team: bool,
    /// A character that comes back into the game here cannot use a town portal.
    no_town_portal: bool,
    /// Centre and radius of the safe zone of a town without trap gates in `Region_S.dat`.
    safe_circle: Option<(i32, i32, i32)>,
}

#[derive(Debug, Default)]
pub struct MapRules(HashMap<i32, MapRule>);

impl MapRules {
    /// Without the file, no map has special rules.
    pub fn load(root: &DataRoot) -> Self {
        let Ok(text) = root.read_text(MAP_RULES) else {
            return Self::default();
        };
        let table = TabFile::parse(&text);
        let mut rules = HashMap::new();
        for row in 2..=table.height() {
            let number = |column| table.get_int(row, column, 0);
            let radius = number("SafeRadius");
            let rule = MapRule {
                no_team: number("NoTeam") != 0,
                no_town_portal: number("NoTownPortal") != 0,
                safe_circle: (radius > 0).then(|| (number("SafeX"), number("SafeY"), radius)),
            };
            rules.insert(number("Map"), rule);
        }
        Self(rules)
    }

    pub fn safe_circle(&self, map: i32) -> Option<(i32, i32, i32)> {
        self.0.get(&map)?.safe_circle
    }

    /// Sets what the rules of the map forbid to a character that comes back into the game there.
    pub fn apply(&self, map: i32, stats: &mut CharacterStats) {
        let rule = self.0.get(&map).copied().unwrap_or_default();
        stats.disabled_team = rule.no_team;
        stats.disabled_use_town_p = rule.no_town_portal;
    }

    /// The rules of the pack `jx`, for tests that do not open a pack.
    #[cfg(test)]
    pub fn of_jx() -> Self {
        let pack = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/jx/server");
        Self::load(&DataRoot::open(pack).expect("packs/jx"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_game_has_its_map_rules() {
        let rules = MapRules::of_jx();
        assert_eq!(rules.safe_circle(121), Some((64000, 143200, 2600)));
        assert_eq!(rules.safe_circle(131), Some((50624, 101600, 2200)));
        assert_eq!(rules.safe_circle(53), None);
        let with = |test: fn(&MapRule) -> bool| {
            let mut maps: Vec<i32> = rules.0.iter().filter(|(_, rule)| test(rule)).map(|(&map, _)| map).collect();
            maps.sort_unstable();
            maps
        };
        assert_eq!(with(|rule| rule.no_team), [208]);
        assert_eq!(with(|rule| rule.no_town_portal), (242..=248).collect::<Vec<_>>());
    }

    #[test]
    fn a_pack_without_the_file_has_no_map_rules() {
        let rules = MapRules::load(&DataRoot::open(env!("CARGO_MANIFEST_DIR")).unwrap());
        assert!(rules.0.is_empty());
        assert_eq!(rules.safe_circle(121), None);
    }
}
