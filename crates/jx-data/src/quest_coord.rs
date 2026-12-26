//! Text coordinates used by the quest journal, independent of rendering or game rules.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextCoord {
    pub range: Range<usize>,
    pub x: i32,
    pub y: i32,
}

/// Parenthesized pairs or standalone HUD x/y. Short slash pairs are counters,
/// not travel targets; ranges, decimals, signed values and embedded IDs are excluded.
pub fn coordinates(text: &str) -> Vec<TextCoord> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let paren = b[i] == b'(';
        if paren {
            i += 1;
        }
        let a = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if a == i {
            i = start + 1;
            continue;
        }
        let x = text[a..i].parse::<i32>().ok();
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let sep = b.get(i).copied();
        if !matches!(sep, Some(b',' | b'/')) || (!paren && sep != Some(b'/')) {
            i = start + 1;
            continue;
        }
        i += 1;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let a = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let y = text[a..i].parse::<i32>().ok();
        if paren {
            while i < b.len() && b[i] == b' ' {
                i += 1;
            }
            if b.get(i) != Some(&b')') {
                i = start + 1;
                continue;
            }
            i += 1;
        }
        let bad_edge = |c: char| c.is_alphanumeric() || matches!(c, '.' | '/' | '-' | '+');
        let right_bad = text[i..].chars().next().is_some_and(|c| {
            c.is_alphanumeric()
                || matches!(c, '/' | '-' | '+')
                || (c == '.' && b.get(i + 1).is_some_and(u8::is_ascii_digit))
        });
        // Parentheses already delimit the pair: map labels need not include
        // a space before them. Bare x/y still needs lexical boundaries.
        let boundary =
            (paren || !text[..start].chars().next_back().is_some_and(bad_edge)) && !right_bad;
        if let (Some(x), Some(y)) = (x, y) {
            let slash = sep == Some(b'/');
            let context = normalize_map(&text[..start]);
            let counter = [
                "cap",
                "cap nhiem vu",
                "ti le",
                "ty le",
                "tien do",
                "hp",
                "mp",
                "sinh luc",
                "noi luc",
            ]
            .iter()
            .any(|s| context.ends_with(s));
            if boundary
                && x > 0
                && y > 0
                && x <= 9999
                && y <= 9999
                && (!slash
                    || (x >= 32 && y >= 32 && !counter && !text[i..].trim_start().starts_with('%')))
            {
                out.push(TextCoord {
                    range: start..i,
                    x,
                    y,
                });
            }
        }
    }
    out
}

pub fn normalize_map(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        let c = match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            c => c,
        };
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

/// The nearest preceding map name wins (the outdoor map after
/// the colon in an indoor doorway label). Subsequent comma-separated points
/// inherit it. Unknown named destinations stay unknown rather than becoming local.
pub fn map_before(text: &str, at: usize, names: &[(i32, String)]) -> Option<i32> {
    let before = &text[..at];
    let scope = if format!(" {}", normalize_map(before)).contains(" cua vao ") {
        // The indoor name identifies the destination of the door, not the
        // map containing the coordinates. Never fall back to it when the
        // outdoor label after ':' is unknown or missing.
        let Some((heading, outdoor)) = before.rsplit_once(':') else {
            return None;
        };
        if !format!(" {}", normalize_map(heading)).contains(" cua vao ") {
            return None;
        }
        outdoor
    } else {
        before
    };
    let prefix = normalize_map(scope);
    let mut matches = Vec::new();
    for (id, name) in names {
        let name = normalize_map(name);
        if name.is_empty() {
            continue;
        }
        for (pos, _) in prefix.match_indices(&name) {
            let end = pos + name.len();
            if (pos == 0 || prefix.as_bytes()[pos - 1] == b' ')
                && (end == prefix.len() || prefix.as_bytes()[end] == b' ')
            {
                matches.push((pos, name.len(), *id));
            }
        }
    }
    matches.sort_unstable_by_key(|&(pos, len, _)| std::cmp::Reverse((pos + len, len)));
    let &(pos, len, id) = matches.first()?;
    (!matches
        .iter()
        .any(|&(p, l, w)| p == pos && l == len && w != id))
    .then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_boundaries_and_counters() {
        let s = "Bạch Thủy Động (182, 195), (190,204); 203/198; 0/5 3/10 10/20 168-176 50/100% cấp 100/200 foo203/198 (1,2)";
        assert_eq!(
            coordinates(s)
                .iter()
                .map(|p| (p.x, p.y))
                .collect::<Vec<_>>(),
            [(182, 195), (190, 204), (203, 198), (1, 2)]
        );
        assert_eq!(coordinates("Đi tới (213,189). Sau đó 203/198.").len(), 2);
        for s in [
            "(-182,195)",
            "(182,195",
            "(2147483648,195)",
            "12.203/198",
            "203/198/199",
        ] {
            assert!(coordinates(s).is_empty(), "{s}");
        }
    }
    #[test]
    fn attached_parentheses_and_overlapping_map_names() {
        assert_eq!(coordinates("Võ Đang Phái(210,195)").len(), 1);
        let names = vec![(81, "Võ Đang Sơn".into()), (999, "Sơn".into())];
        let text = "Võ Đang Sơn (210,195)";
        assert_eq!(map_before(text, text.find('(').unwrap(), &names), Some(81));
    }

    #[test]
    fn doorway_with_unknown_outdoor_map_does_not_target_indoor_world() {
        let names = vec![(84, "Tử Tiêu Đại Điện".into())];
        let text = "Cửa vào Tử Tiêu Đại Điện: Ngoại thành chưa có tên (210,195)";
        assert_eq!(map_before(text, text.find('(').unwrap(), &names), None);
        let text = "Vị trí: Cửa vào Tử Tiêu Đại Điện: Ngoại thành chưa có tên (210,195)";
        assert_eq!(map_before(text, text.find('(').unwrap(), &names), None);
        let text = "Vị trí: Cửa vào Tử Tiêu Đại Điện(210,195)";
        assert_eq!(map_before(text, text.find('(').unwrap(), &names), None);
        let text = "Cửa vào Tử Tiêu Đại Điện(210,195)";
        assert_eq!(map_before(text, text.find('(').unwrap(), &names), None);
    }

    #[test]
    fn doorway_uses_map_after_colon_and_normalizes_names() {
        let names = vec![(81, "Võ Đang Phái".into()), (84, "Tử Tiêu Đại Điện".into())];
        let s = "Cửa vào Tử Tiêu Đại Điện: VO DANG PHAI (210, 195)";
        assert_eq!(map_before(s, s.find('(').unwrap(), &names), Some(81));
        let s = "Tử Tiêu Đại Điện (210,195)";
        assert_eq!(map_before(s, s.find('(').unwrap(), &names), Some(84));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waypoint {
    pub world: i32,
    pub x: i32,
    pub y: i32,
}

pub fn mapped_coordinates(text: &str, names: &[(i32, String)]) -> Vec<(TextCoord, Option<i32>)> {
    let mut end = 0;
    let mut last_map = None;
    coordinates(text)
        .into_iter()
        .map(|point| {
            let between = &text[end..point.range.start];
            let map = map_before(between, between.len(), names).or_else(|| {
                let normalized = normalize_map(between);
                (normalized.is_empty() || normalized == "va")
                    .then_some(last_map)
                    .flatten()
            });
            last_map = map;
            end = point.range.end;
            (point, map)
        })
        .collect()
}

pub fn parse_waypoints(s: &str) -> Vec<Waypoint> {
    s.split(';')
        .filter_map(|p| {
            let (w, xy) = p.split_once(':')?;
            let (x, y) = xy.split_once(',')?;
            let p = Waypoint {
                world: w.parse().ok()?,
                x: x.parse().ok()?,
                y: y.parse().ok()?,
            };
            (p.world > 0 && p.x > 0 && p.x <= 9999 && p.y > 0 && p.y <= 9999).then_some(p)
        })
        .collect()
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    #[test]
    fn inherits_only_coordinate_lists_and_selects_nearest_map() {
        let names = vec![
            (81, "Võ Đang Phái".into()),
            (84, "Tử Tiêu Đại Điện".into()),
            (90, "Phục Ngưu Sơn Đông".into()),
        ];
        let points=mapped_coordinates("Cửa vào Tử Tiêu Đại Điện: Võ Đang Phái (210,195), (212,196); Phục Ngưu Sơn Đông gặp quái (227,216)",&names);
        assert_eq!(
            points.iter().map(|(_, w)| *w).collect::<Vec<_>>(),
            [Some(81), Some(81), Some(90)]
        );
        let mut ambiguous = names;
        ambiguous.push((999, "Võ Đang Phái".into()));
        assert_eq!(
            map_before("Võ Đang Phái", "Võ Đang Phái".len(), &ambiguous),
            None
        );
        assert_eq!(
            parse_waypoints("81:210,195;0:1,1;1:0,2;-1:5,6;bad;90:227,216").len(),
            2
        );
    }
}
