//! Client-side item catalog loader for the admin `Công cụ thử` Kho Vật Phẩm grid.
//!
//! Reads directly from SHXT 2006 client tables (`data/client/settings/item/*.txt`) so the
//! 10-column `.spr` icon grid and preview box can browse and filter the entire catalog locally
//! with zero network lag while all item grants still execute through server-side `test_tool`
//! commands gated by `is_admin`.

use bevy::prelude::*;

use crate::files::Files;
use crate::inv_ui::ClientItem;

/// The 6 categories shown at the top of Tab Đồ (matching the classic Kho Vật Phẩm layout).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CatalogCat {
    #[default]
    MagicScript,
    QuestKey,
    Gold,
    Equip,
    Potion,
    Ore,
}

impl CatalogCat {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::MagicScript, "MagicScript"),
        (Self::QuestKey, "QuestKey"),
        (Self::Gold, "Hoàng Kim"),
        (Self::Equip, "Trang Bị"),
        (Self::Potion, "Thuốc"),
        (Self::Ore, "Khoáng"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemSearchMode {
    #[default]
    Name,
    Id,
}

impl ItemSearchMode {
    pub const ALL: [(Self, &'static str); 2] = [(Self::Name, "Tên"), (Self::Id, "ID")];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Tên",
            Self::Id => "ID",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Name => "Nhập tên vật phẩm...",
            Self::Id => "Nhập ID",
        }
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct CatalogEntry {
    /// Server key understood by `test_tool item_add <key> [qty]`.
    pub key: String,
    pub cat: CatalogCat,
    /// Short human-facing ID shown in the Preview box and matched in `ItemSearchMode::Id`.
    pub display_id: String,
    pub name: String,
    pub folded_name: String,
    pub stack_max: u16,
    pub script: String,
    pub spr: String,
    pub detail: u16,
    pub particular: u16,
    pub level: i32,
    pub quality: u8,
    pub customizable: bool,
    pub fixed_series: Option<u8>,
    pub preview_item: ClientItem,
}

#[derive(Resource, Default)]
pub struct TestToolItemCatalog {
    pub loaded: bool,
    pub entries: Vec<CatalogEntry>,
}

/// Folds Vietnamese diacritics and ASCII uppercase to lowercase ASCII for accent-free search.
pub fn fold_vi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ'
            | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => 'e',
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ'
            | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => 'u',
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            'đ' => 'd',
            c => c,
        };
        out.push(mapped);
    }
    out
}

fn is_ore_magicscript(detail: u16, particular: u16) -> bool {
    detail == 1 && matches!(particular, 147 | 149..=154 | 200..=205)
}

fn parse_i32(cols: &[&str], idx: Option<usize>, default: i32) -> i32 {
    idx.and_then(|i| cols.get(i))
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

fn parse_str<'a>(cols: &[&'a str], idx: Option<usize>) -> &'a str {
    idx.and_then(|i| cols.get(i)).map(|s| s.trim()).unwrap_or("")
}

fn header_col(head: &[&str], names: &[&str]) -> Option<usize> {
    head.iter().position(|h| {
        let cleaned = h.trim().trim_start_matches('\u{feff}');
        names.iter().any(|&n| cleaned == n)
    })
}

fn default_equip_dims(detail: u16, particular: u16) -> (u8, u8) {
    match detail {
        0 => match particular {
            0 | 1 => (1, 3),
            2 | 3 => (1, 4),
            4 | 5 => (2, 3),
            _ => (1, 3),
        },
        1 => match particular {
            2 => (2, 2),
            _ => (1, 1),
        },
        2 | 10 => (2, 3),
        3 => (1, 1),
        4 | 6 => (2, 1),
        5 | 7 => (2, 2),
        8 | 9 => (1, 2),
        _ => (1, 1),
    }
}

impl TestToolItemCatalog {
    pub fn ensure_loaded(&mut self, files: &Files) {
        if self.loaded {
            return;
        }
        *self = Self::load(files);
    }

    pub fn load(files: &Files) -> Self {
        let mut entries = Vec::with_capacity(2600);
        load_magicscript_and_ores(files, &mut entries);
        load_questkey(files, &mut entries);
        load_gold_equips(files, &mut entries);
        load_equips(files, &mut entries);
        load_potions_and_portals(files, &mut entries);
        Self { loaded: true, entries }
    }

    pub fn by_key(&self, key: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|e| e.key == key)
    }

    pub fn count_in_cat(&self, cat: CatalogCat) -> usize {
        self.entries.iter().filter(|e| e.cat == cat).count()
    }

    /// Filter entries by category, search mode (`Name` or `Id`), and query string.
    /// In `Id` mode, exact matches on `display_id` or `particular` are ranked first.
    pub fn filter(&self, cat: CatalogCat, mode: ItemSearchMode, query: &str) -> Vec<usize> {
        let trimmed = query.trim();
        let tokens: Vec<String> = fold_vi(trimmed)
            .split_whitespace()
            .map(str::to_string)
            .collect();

        let mut exact: Vec<usize> = Vec::new();
        let mut rest: Vec<usize> = Vec::new();
        let q_low = trimmed.to_ascii_lowercase();

        for (idx, entry) in self.entries.iter().enumerate() {
            if entry.cat != cat {
                continue;
            }
            if tokens.is_empty() {
                rest.push(idx);
                continue;
            }
            match mode {
                ItemSearchMode::Name => {
                    if tokens
                        .iter()
                        .all(|t| entry.folded_name.contains(t.as_str()) || entry.display_id.eq_ignore_ascii_case(t))
                    {
                        rest.push(idx);
                    }
                }
                ItemSearchMode::Id => {
                    let id_low = entry.display_id.to_ascii_lowercase();
                    let key_low = entry.key.to_ascii_lowercase();
                    if id_low == q_low
                        || entry.particular.to_string() == q_low
                        || entry.detail.to_string() == q_low && entry.cat == CatalogCat::QuestKey
                    {
                        exact.push(idx);
                    } else if id_low.contains(&q_low) || key_low.contains(&q_low) {
                        rest.push(idx);
                    }
                }
            }
        }
        exact.extend(rest);
        exact
    }
}

fn load_magicscript_and_ores(files: &Files, out: &mut Vec<CatalogEntry>) {
    let text = files
        .text("settings/item/004/magicscript.txt")
        .or_else(|| files.text("settings/item/magicscript.txt"));
    let Some(text) = text else { return };
    let mut lines = text.lines();
    let Some(hdr_line) = lines.next() else { return };
    let head: Vec<&str> = hdr_line.split('\t').collect();

    let c_name = header_col(&head, &["名称"]).unwrap_or(0);
    let c_genre = header_col(&head, &["ItemGenre", "道具种类"]);
    let c_detail = header_col(&head, &["DetailType", "具体类别"]);
    let c_part = header_col(&head, &["ParticularType", "详细类别"]);
    let c_icon = header_col(&head, &["动画文件名"]);
    let c_w = header_col(&head, &["宽度"]);
    let c_h = header_col(&head, &["高度"]);
    let c_price = header_col(&head, &["价格"]);
    let c_level = header_col(&head, &["等级"]);
    let c_stack = header_col(&head, &["是否叠放"]);
    let c_script = header_col(&head, &["脚本名(参数1)", "脚本名"]);

    for raw in lines {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let name = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let genre = parse_i32(&cols, c_genre, 6).clamp(0, 255) as u8;
        let detail = parse_i32(&cols, c_detail, 0).clamp(0, u16::MAX as i32) as u16;
        let particular = parse_i32(&cols, c_part, 0).clamp(0, u16::MAX as i32) as u16;
        let spr = parse_str(&cols, c_icon).to_string();
        let width = parse_i32(&cols, c_w, 1).clamp(1, 6) as u8;
        let height = parse_i32(&cols, c_h, 1).clamp(1, 10) as u8;
        let price = parse_i32(&cols, c_price, 0).max(0);
        let level = parse_i32(&cols, c_level, 1).max(1);
        let stackable = parse_i32(&cols, c_stack, 0) > 0;
        let script = parse_str(&cols, c_script).to_string();

        if is_ore_magicscript(detail, particular) {
            // Expose levels 1..=10 for Huyền Tinh (147) so admins can grab any tier directly,
            // plus level 1 & level 10 for each enchasing ore type.
            let tiers: &[i32] = if particular == 147 {
                &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
            } else {
                &[1, 5, 10]
            };
            for &lv in tiers {
                let tier_name = format!("{name} (cấp {lv})");
                let preview = ClientItem {
                    uid: 0,
                    genre,
                    count: 1,
                    price,
                    detail,
                    particular,
                    series: 0,
                    level: lv,
                    req_level: 1,
                    durability: -1,
                    width,
                    height,
                    icon: spr.clone(),
                    name: name.to_string(),
                    ..Default::default()
                };
                out.push(CatalogEntry {
                    key: format!("ore:{detail}:{particular}:{lv}"),
                    cat: CatalogCat::Ore,
                    display_id: format!("{particular}:{lv}"),
                    folded_name: fold_vi(&tier_name),
                    name: tier_name,
                    stack_max: 1,
                    script: script.clone(),
                    spr: spr.clone(),
                    detail,
                    particular,
                    level: lv,
                    quality: 0,
                    customizable: false,
                    fixed_series: None,
                    preview_item: preview,
                });
            }
            continue;
        }

        let stack_max = if stackable { 50 } else { 1 };
        let preview = ClientItem {
            uid: 0,
            genre,
            count: 1,
            price,
            detail,
            particular,
            series: 0,
            level,
            req_level: 1,
            durability: -1,
            width,
            height,
            icon: spr.clone(),
            name: name.to_string(),
            ..Default::default()
        };
        out.push(CatalogEntry {
            key: format!("si:{genre}:{detail}:{particular}"),
            cat: CatalogCat::MagicScript,
            display_id: particular.to_string(),
            folded_name: fold_vi(name),
            name: name.to_string(),
            stack_max,
            script,
            spr,
            detail,
            particular,
            level,
            quality: 0,
            customizable: false,
            fixed_series: None,
            preview_item: preview,
        });
    }
}

fn load_questkey(files: &Files, out: &mut Vec<CatalogEntry>) {
    let Some(text) = files.text("settings/item/questkey.txt") else { return };
    let mut lines = text.lines();
    let Some(hdr_line) = lines.next() else { return };
    let head: Vec<&str> = hdr_line.split('\t').collect();

    let c_name = header_col(&head, &["名称"]).unwrap_or(0);
    let c_genre = header_col(&head, &["道具种类", "ItemGenre"]);
    let c_detail = header_col(&head, &["具体类别", "DetailType"]);
    let c_part = header_col(&head, &["详细类别", "ParticularType"]);
    let c_icon = header_col(&head, &["动画文件名"]);
    let c_w = header_col(&head, &["宽度"]);
    let c_h = header_col(&head, &["高度"]);
    let c_price = header_col(&head, &["价格"]);

    for raw in lines {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let name = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let genre = parse_i32(&cols, c_genre, 4).clamp(0, 255) as u8;
        let detail = parse_i32(&cols, c_detail, 0).clamp(0, u16::MAX as i32) as u16;
        let particular = parse_i32(&cols, c_part, 0).clamp(0, u16::MAX as i32) as u16;
        let spr = parse_str(&cols, c_icon).to_string();
        let width = parse_i32(&cols, c_w, 1).clamp(1, 6) as u8;
        let height = parse_i32(&cols, c_h, 1).clamp(1, 10) as u8;
        let price = parse_i32(&cols, c_price, 0).max(0);

        let display_id = if particular == 0 {
            detail.to_string()
        } else {
            format!("{detail}:{particular}")
        };
        let preview = ClientItem {
            uid: 0,
            genre,
            count: 1,
            price,
            detail,
            particular,
            series: 0,
            level: 1,
            req_level: 1,
            durability: -1,
            width,
            height,
            icon: spr.clone(),
            name: name.to_string(),
            ..Default::default()
        };
        out.push(CatalogEntry {
            key: format!("si:{genre}:{detail}:{particular}"),
            cat: CatalogCat::QuestKey,
            display_id,
            folded_name: fold_vi(name),
            name: name.to_string(),
            stack_max: 1,
            script: String::new(),
            spr,
            detail,
            particular,
            level: 1,
            quality: 0,
            customizable: false,
            fixed_series: None,
            preview_item: preview,
        });
    }
}

fn load_gold_equips(files: &Files, out: &mut Vec<CatalogEntry>) {
    let Some(text) = files.text("settings/item/004/goldequip.txt") else { return };
    let mut gold_id: u16 = 0;
    for raw in text.lines().skip(1) {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 53 {
            continue;
        }
        let name = cols[0].trim();
        if name.is_empty() {
            continue;
        }
        gold_id = gold_id.saturating_add(1);
        let col_i32 = |i: usize, def: i32| -> i32 {
            cols.get(i)
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(def)
        };
        let genre = col_i32(1, 0).clamp(0, 255) as u8;
        let detail = col_i32(2, 0).clamp(0, u16::MAX as i32) as u16;
        let particular = col_i32(3, 0).clamp(0, u16::MAX as i32) as u16;
        let spr = cols[4].trim().to_string();
        let (dw, dh) = default_equip_dims(detail, particular);
        let width = col_i32(6, i32::from(dw)).clamp(1, 6) as u8;
        let height = col_i32(7, i32::from(dh)).clamp(1, 10) as u8;
        let series = col_i32(9, 0).clamp(0, 4) as u8;
        let price = col_i32(10, 99999).max(0);
        let level = col_i32(11, 10).clamp(1, 10);

        let mut min_dmg = 0;
        let mut max_dmg = 0;
        let mut defense = 0;
        let mut max_durability = 0;
        for s in 0..7 {
            let ty = col_i32(13 + s * 3, 0);
            let vmin = col_i32(14 + s * 3, 0);
            let vmax = col_i32(15 + s * 3, vmin);
            let avg = (vmin + vmax) / 2;
            match ty {
                28 => min_dmg += avg.max(0),
                29 => max_dmg += avg.max(0),
                30 => defense += avg.max(0),
                31 => max_durability += avg.max(0),
                _ => {}
            }
        }
        let mut req_level = 1;
        let mut req_sex = None;
        let mut req_faction = None;
        for r in 0..6 {
            let ty = col_i32(34 + r * 2, 0);
            let val = col_i32(35 + r * 2, 0);
            match ty {
                36 => req_level = val.max(1),
                38 => req_sex = Some(val.clamp(0, 1) as u8),
                39 => req_faction = Some(val.clamp(0, 9) as u8),
                _ => {}
            }
        }

        let preview = ClientItem {
            uid: 0,
            genre,
            count: 1,
            price,
            detail,
            particular,
            series,
            level,
            req_level,
            req_sex,
            req_faction,
            quality: 2,
            min_dmg,
            max_dmg,
            defense,
            durability: if max_durability > 0 { max_durability } else { -1 },
            max_durability,
            width,
            height,
            gold_id,
            icon: spr.clone(),
            name: name.to_string(),
            ..Default::default()
        };
        out.push(CatalogEntry {
            key: format!("ge:{gold_id}"),
            cat: CatalogCat::Gold,
            display_id: gold_id.to_string(),
            folded_name: fold_vi(name),
            name: name.to_string(),
            stack_max: 1,
            script: String::new(),
            spr,
            detail,
            particular,
            level,
            quality: 2,
            customizable: false,
            fixed_series: Some(series),
            preview_item: preview,
        });
    }
}

fn load_equips(files: &Files, out: &mut Vec<CatalogEntry>) {
    const EQUIP_TABLES: [(&str, u16); 11] = [
        ("meleeweapon", 0),
        ("rangeweapon", 1),
        ("armor", 2),
        ("ring", 3),
        ("amulet", 4),
        ("boot", 5),
        ("belt", 6),
        ("helm", 7),
        ("cuff", 8),
        ("pendant", 9),
        ("horse", 10),
    ];

    for (file_stem, fallback_detail) in EQUIP_TABLES {
        let path = format!("settings/item/{file_stem}.txt");
        let Some(text) = files.text(&path) else { continue };
        let mut lines = text.lines();
        let Some(hdr_line) = lines.next() else { continue };
        let head: Vec<&str> = hdr_line.split('\t').collect();

        let c_name = header_col(&head, &["名称"]).unwrap_or(0);
        let c_detail = header_col(&head, &["具体类别", "DetailType"]);
        let c_part = header_col(&head, &["详细类别", "ParticularType"]);
        let c_icon = header_col(&head, &["动画文件名"]);
        let c_w = header_col(&head, &["宽度"]);
        let c_h = header_col(&head, &["高度"]);
        let c_series = header_col(&head, &["五行属性"]);
        let c_price = header_col(&head, &["价格"]);
        let c_level = header_col(&head, &["等级"]);
        let c_base1 = header_col(&head, &["基础属性1类型"]);
        let c_req1 = header_col(&head, &["需求属性1类型"]);

        for raw in lines {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            let name = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let detail = parse_i32(&cols, c_detail, i32::from(fallback_detail))
                .clamp(0, u16::MAX as i32) as u16;
            let particular = parse_i32(&cols, c_part, 0).clamp(0, u16::MAX as i32) as u16;
            let level = parse_i32(&cols, c_level, 1).max(1);
            let spr = parse_str(&cols, c_icon).to_string();
            let (dw, dh) = default_equip_dims(detail, particular);
            let width = parse_i32(&cols, c_w, i32::from(dw)).clamp(1, 6) as u8;
            let height = parse_i32(&cols, c_h, i32::from(dh)).clamp(1, 10) as u8;
            let price = parse_i32(&cols, c_price, 0).max(0);
            let mut req_series = c_series
                .and_then(|i| cols.get(i))
                .and_then(|s| s.trim().parse::<i32>().ok())
                .filter(|&v| (0..=4).contains(&v))
                .map(|v| v as u8);

            let mut min_dmg = 0;
            let mut max_dmg = 0;
            let mut defense = 0;
            let mut max_durability = 0;
            if let Some(b0) = c_base1 {
                for s in 0..7 {
                    let ty = parse_i32(&cols, Some(b0 + s * 3), 0);
                    let vmin = parse_i32(&cols, Some(b0 + s * 3 + 1), 0);
                    let vmax = parse_i32(&cols, Some(b0 + s * 3 + 2), vmin);
                    let avg = (vmin + vmax) / 2;
                    match ty {
                        28 => min_dmg += avg.max(0),
                        29 => max_dmg += avg.max(0),
                        30 => defense += avg.max(0),
                        31 => max_durability += avg.max(0),
                        _ => {}
                    }
                }
            }
            let mut req_level = 1;
            let mut req_sex = None;
            if let Some(r0) = c_req1 {
                for r in 0..6 {
                    let ty = parse_i32(&cols, Some(r0 + r * 2), 0);
                    let val = parse_i32(&cols, Some(r0 + r * 2 + 1), 0);
                    match ty {
                        36 => req_level = val.max(1),
                        37 if (0..=4).contains(&val) => req_series = Some(val as u8),
                        38 => req_sex = Some(val.clamp(0, 1) as u8),
                        _ => {}
                    }
                }
            }

            let preview = ClientItem {
                uid: 0,
                genre: 0,
                count: 1,
                price,
                detail,
                particular,
                series: req_series.unwrap_or(0),
                level,
                req_level,
                req_sex,
                quality: 0,
                min_dmg,
                max_dmg,
                defense,
                durability: if max_durability > 0 { max_durability } else { -1 },
                max_durability,
                width,
                height,
                icon: spr.clone(),
                name: name.to_string(),
                ..Default::default()
            };
            out.push(CatalogEntry {
                key: format!("eq:{detail}:{particular}:{level}"),
                cat: CatalogCat::Equip,
                display_id: format!("{detail}:{particular}:{level}"),
                folded_name: fold_vi(name),
                name: name.to_string(),
                stack_max: 1,
                script: String::new(),
                spr,
                detail,
                particular,
                level,
                quality: 0,
                customizable: detail <= 9,
                fixed_series: req_series,
                preview_item: preview,
            });
        }
    }
}

fn load_potions_and_portals(files: &Files, out: &mut Vec<CatalogEntry>) {
    if let Some(text) = files.text("settings/item/potion.txt") {
        let mut lines = text.lines();
        if let Some(hdr_line) = lines.next() {
            let head: Vec<&str> = hdr_line.split('\t').collect();
            let c_name = header_col(&head, &["名称"]).unwrap_or(0);
            let c_detail = header_col(&head, &["具体类别", "DetailType"]);
            let c_icon = header_col(&head, &["动画文件名"]);
            let c_price = header_col(&head, &["价格"]);
            let c_level = header_col(&head, &["等级"]);
            let c_a1 = header_col(&head, &["药品属性1"]);

            for raw in lines {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').collect();
                let name = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                let detail = parse_i32(&cols, c_detail, 0).clamp(0, u16::MAX as i32) as u16;
                let level = parse_i32(&cols, c_level, 1).max(1);
                let price = parse_i32(&cols, c_price, 0).max(0);
                let spr = parse_str(&cols, c_icon).to_string();
                let mut magic = Vec::new();
                let mut magic_times = Vec::new();
                if let Some(a0) = c_a1 {
                    for k in 0..2 {
                        let attr = parse_i32(&cols, Some(a0 + k * 3), 0);
                        let val = parse_i32(&cols, Some(a0 + k * 3 + 1), 0);
                        let tm = parse_i32(&cols, Some(a0 + k * 3 + 2), 0);
                        if attr > 0 {
                            magic.push((attr as u16, val));
                            magic_times.push(tm);
                        }
                    }
                }
                let preview = ClientItem {
                    uid: 0,
                    genre: 1,
                    count: 1,
                    price,
                    detail,
                    particular: 0,
                    level,
                    req_level: 1,
                    durability: -1,
                    width: 1,
                    height: 1,
                    magic,
                    magic_times,
                    icon: spr.clone(),
                    name: name.to_string(),
                    ..Default::default()
                };
                out.push(CatalogEntry {
                    key: format!("pt:{detail}:{level}"),
                    cat: CatalogCat::Potion,
                    display_id: format!("{detail}:{level}"),
                    folded_name: fold_vi(name),
                    name: name.to_string(),
                    stack_max: 99,
                    script: String::new(),
                    spr,
                    detail,
                    particular: 0,
                    level,
                    quality: 0,
                    customizable: false,
                    fixed_series: None,
                    preview_item: preview,
                });
            }
        }
    }

    if let Some(text) = files.text("settings/item/townportal.txt") {
        let mut lines = text.lines();
        if let Some(hdr_line) = lines.next() {
            let head: Vec<&str> = hdr_line.split('\t').collect();
            let c_name = header_col(&head, &["名称"]).unwrap_or(0);
            let c_icon = header_col(&head, &["动画文件名"]);
            let c_price = header_col(&head, &["价格"]);
            for raw in lines {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').collect();
                let name = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                let spr = parse_str(&cols, c_icon).to_string();
                let price = parse_i32(&cols, c_price, 0).max(0);
                let preview = ClientItem {
                    uid: 0,
                    genre: 5,
                    count: 1,
                    price,
                    level: 1,
                    req_level: 1,
                    durability: -1,
                    width: 1,
                    height: 1,
                    icon: spr.clone(),
                    name: name.to_string(),
                    ..Default::default()
                };
                out.push(CatalogEntry {
                    key: "si:5:0:0".into(),
                    cat: CatalogCat::Potion,
                    display_id: "5:0".into(),
                    folded_name: fold_vi(name),
                    name: name.to_string(),
                    stack_max: 50,
                    script: String::new(),
                    spr,
                    detail: 0,
                    particular: 0,
                    level: 1,
                    quality: 0,
                    customizable: false,
                    fixed_series: None,
                    preview_item: preview,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(key: &str, cat: CatalogCat, display_id: &str, name: &str, particular: u16) -> CatalogEntry {
        CatalogEntry {
            key: key.into(),
            cat,
            display_id: display_id.into(),
            folded_name: fold_vi(name),
            name: name.into(),
            stack_max: 50,
            script: String::new(),
            spr: r"\spr\item\test.spr".into(),
            detail: 0,
            particular,
            level: 1,
            quality: 0,
            customizable: false,
            fixed_series: None,
            preview_item: ClientItem { name: name.into(), ..Default::default() },
        }
    }

    #[test]
    fn filter_by_name_and_id_orders_exact_id_first() {
        let cat = TestToolItemCatalog {
            loaded: true,
            entries: vec![
                mk_entry("si:6:1:10", CatalogCat::MagicScript, "10", "Tẩy Tủy Kinh", 10),
                mk_entry("si:6:1:1", CatalogCat::MagicScript, "1", "Võ Lâm Mật Tịch", 1),
                mk_entry("si:6:1:21", CatalogCat::MagicScript, "21", "Thiên Sơn Bảo Lộ", 21),
                mk_entry("ge:1", CatalogCat::Gold, "1", "Mộng Long Tăng Mão", 0),
            ],
        };

        let by_name = cat.filter(CatalogCat::MagicScript, ItemSearchMode::Name, "tay tuy");
        assert_eq!(by_name, vec![0]);

        let by_id = cat.filter(CatalogCat::MagicScript, ItemSearchMode::Id, "1");
        assert_eq!(by_id[0], 1, "exact ID=1 must rank before 10 and 21");
        assert_eq!(by_id.len(), 3);
    }

    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    #[test]
    fn loads_all_six_categories_from_client_data() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan(&root);
        let cat = TestToolItemCatalog::load(&files);
        assert!(cat.loaded);
        assert!(cat.count_in_cat(CatalogCat::MagicScript) > 500);
        assert!(cat.count_in_cat(CatalogCat::QuestKey) > 100);
        assert!(cat.count_in_cat(CatalogCat::Gold) > 100);
        assert!(cat.count_in_cat(CatalogCat::Equip) > 500);
        assert!(cat.count_in_cat(CatalogCat::Potion) >= 30);
        assert!(cat.count_in_cat(CatalogCat::Ore) >= 10);
        assert!(
            cat.entries.iter().any(|e| e.cat == CatalogCat::MagicScript && !e.spr.is_empty()),
            "entries must include .spr paths"
        );
    }
}
