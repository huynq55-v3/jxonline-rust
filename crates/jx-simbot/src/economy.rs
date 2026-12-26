//! Economy safety filters, stall pricing, and anti-overlap stall placement.

use jx_role::{ItemData, MagicLineData};

use crate::config::{BlockedOptionRule, StallAnchor};

/// Blocks items carrying high-tier magic attributes from being listed in stalls
/// or offered in trades (checked before any scam roll).
#[derive(Clone, Debug, Default)]
pub struct OptionFilter {
    rules: Vec<BlockedOptionRule>,
}

impl OptionFilter {
    pub fn new(rules: Vec<BlockedOptionRule>) -> Self {
        Self { rules }
    }

    pub fn rules(&self) -> &[BlockedOptionRule] {
        &self.rules
    }

    /// Returns true if a single magic line meets or exceeds any blocking rule.
    /// Rules with `magic_id == 0` are ignored for ID matching (reserved for named
    /// aliases resolved upstream).
    pub fn is_line_blocked(&self, line: &MagicLineData) -> bool {
        self.rules.iter().any(|rule| {
            rule.magic_id != 0 && rule.magic_id == line.attr_id && line.val >= rule.min_value
        })
    }

    /// Returns true if any magic line on `item` is blocked.
    pub fn is_item_blocked(&self, item: &ItemData) -> bool {
        item.magic.iter().any(|line| self.is_line_blocked(line))
    }

    /// Filter a list of items, returning only those safe to list or trade.
    pub fn allow_items<'a>(&self, items: &'a [ItemData]) -> Vec<&'a ItemData> {
        items.iter().filter(|it| !self.is_item_blocked(it)).collect()
    }
}

/// Deterministic price variance in `[base * (1 - v), base * (1 + v)]`.
/// `unit_roll` should be in `0.0..=1.0`.
pub fn price_with_variance(base_price: i32, variance: f64, unit_roll: f64) -> i32 {
    if base_price <= 0 {
        return 0;
    }
    let v = variance.max(0.0);
    let r = unit_roll.clamp(0.0, 1.0);
    let mult = 1.0 - v + 2.0 * v * r;
    ((base_price as f64) * mult).round().max(1.0) as i32
}

/// Pick a non-overlapping `(world, x, y)` stall coordinate inside `anchor.radius`
/// keeping at least `anchor.min_spacing` Euclidean distance from `occupied`.
///
/// Uses a deterministic golden-angle spiral so bots line up cleanly along market
/// streets without stacking on a single tile.
pub fn pick_stall_position(
    anchor: &StallAnchor,
    occupied: &[(i32, i32, i32)],
    seed: u32,
) -> Option<(i32, i32, i32)> {
    let min_sq = (anchor.min_spacing as i64) * (anchor.min_spacing as i64);
    let radius = anchor.radius as f64;
    let golden_angle = 2.399_963_229_728_653_f64;

    let is_clear = |x: i32, y: i32| -> bool {
        occupied.iter().all(|&(ow, ox, oy)| {
            if ow != anchor.world {
                return true;
            }
            let dx = (x - ox) as i64;
            let dy = (y - oy) as i64;
            dx * dx + dy * dy >= min_sq
        })
    };

    // Try up to 256 deterministic spiral candidates inside the anchor disc.
    for i in 0..256u32 {
        let idx = i.wrapping_add(seed % 37);
        let t = ((idx % 256) as f64 + 0.5) / 256.0;
        let r = radius * t.sqrt();
        let theta = (idx as f64) * golden_angle;
        let x = anchor.x + (r * theta.cos()).round() as i32;
        let y = anchor.y + (r * theta.sin()).round() as i32;
        if is_clear(x, y) {
            return Some((anchor.world, x, y));
        }
    }
    None
}

/// Pick a greeting from `greetings` deterministically using `seed`.
pub fn pick_greeting(greetings: &[String], seed: u32) -> String {
    if greetings.is_empty() {
        return "Ban do gia mem, ghe xem nhe!".to_string();
    }
    let idx = (seed as usize) % greetings.len();
    greetings[idx].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_item(name: &str, magic: Vec<MagicLineData>) -> ItemData {
        ItemData {
            uid: 1,
            name: name.into(),
            genre: 0,
            count: 1,
            detail: 0,
            particular: 1,
            series: 0,
            level: 5,
            req_level: 10,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 1000,
            icon: String::new(),
            obj_idx: 0,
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
            base_price: 1000,
            magic,
        }
    }

    #[test]
    fn option_filter_blocks_at_and_above_threshold() {
        let filter = OptionFilter::new(vec![
            BlockedOptionRule {
                magic_id: 114,
                name: "all_resists".into(),
                min_value: 20,
            },
            BlockedOptionRule {
                magic_id: 115,
                name: "attack_speed".into(),
                min_value: 30,
            },
        ]);

        let low = test_item(
            "Low Ring",
            vec![MagicLineData {
                attr_id: 114,
                val: 19,
                param3: 0,
            }],
        );
        let exact = test_item(
            "Exact Ring",
            vec![MagicLineData {
                attr_id: 114,
                val: 20,
                param3: 0,
            }],
        );
        let high = test_item(
            "Fast Blade",
            vec![MagicLineData {
                attr_id: 115,
                val: 35,
                param3: 0,
            }],
        );

        assert!(!filter.is_item_blocked(&low));
        assert!(filter.is_item_blocked(&exact));
        assert!(filter.is_item_blocked(&high));
        assert_eq!(filter.allow_items(&[low, exact, high]).len(), 1);
    }

    #[test]
    fn stall_positions_respect_min_spacing_and_radius() {
        let anchor = StallAnchor {
            world: 53,
            x: 1620,
            y: 3220,
            radius: 180,
            min_spacing: 48,
        };
        let mut occupied = Vec::new();
        for seed in 0..12u32 {
            let pos = pick_stall_position(&anchor, &occupied, seed).expect("free stall slot");
            assert_eq!(pos.0, 53);
            let dist_from_center =
                (((pos.1 - anchor.x) as f64).hypot((pos.2 - anchor.y) as f64)).round() as i32;
            assert!(dist_from_center <= anchor.radius + 1);
            for &(ow, ox, oy) in &occupied {
                if ow == pos.0 {
                    let d = ((pos.1 - ox) as f64).hypot((pos.2 - oy) as f64);
                    assert!(d + 1e-6 >= anchor.min_spacing as f64, "too close: {d}");
                }
            }
            occupied.push(pos);
        }
    }

    #[test]
    fn pricing_applies_variance_bounds() {
        assert_eq!(price_with_variance(10_000, 0.2, 0.0), 8_000);
        assert_eq!(price_with_variance(10_000, 0.2, 0.5), 10_000);
        assert_eq!(price_with_variance(10_000, 0.2, 1.0), 12_000);
        assert_eq!(price_with_variance(0, 0.2, 0.5), 0);
    }
}
