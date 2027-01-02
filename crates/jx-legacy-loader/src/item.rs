//! Legacy JX `.txt`/`.ini` loaders for `jx-item` (`meleeweapon.txt`..`horse.txt`,
//! `magicattrib.txt`, `004/goldequip.txt`, `004/magicattriblevel.txt`, `buysell.txt`,
//! `goods.txt`, `ABradeRate.ini`, `npcdroprate.ini`).

use std::collections::HashMap;
use jx_data::{DataRoot, IniFile, TabFile};
use jx_item::{
    default_item_dims, DropItemParam, DropRateTable, EnchaseRow, ForbitItemRule,
    GoldEquipTemplate, GoldMagicRow, ItemCatalog, ItemTemplate, MagicAttrRow, PotionEffect,
    PotionTemplate, RepairParams, ShopGoodSpec, SimpleItemTemplate, StackRule, BAG_GRID_H,
    BAG_GRID_W, ITEM_GENRE_EQUIP, ITEM_GENRE_MAGIC, ITEM_GENRE_QUEST, ITEM_GENRE_TOWNPORTAL,
};

/// Parse `settings/item/004/*_stack.txt` (`KBPT_*::SetItemStackProp` `0x081f9cc0`/`0x081f9d40`).
/// Key is 1-based data row index (`file_line - 1`); later rows overwrite earlier rows.
pub fn parse_item_stack_table(txt: &str) -> HashMap<usize, StackRule> {
    let mut out = HashMap::new();
    for raw in txt.lines().skip(1) {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        let Some(idx) = cols.first().and_then(|s| s.parse::<usize>().ok()).filter(|&i| i >= 1) else {
            continue;
        };
        let max_stack = cols.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        if max_stack <= 1 {
            out.remove(&idx);
            continue;
        }
        let flag = |c: usize| cols.get(c).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0) != 0;
        out.insert(
            idx,
            StackRule {
                max_stack: max_stack.clamp(2, u16::MAX as i32) as u16,
                cmp_level: flag(2),
                cmp_series: flag(3),
                cmp_magic_levels: [flag(5), flag(6), flag(7), flag(8), flag(9), flag(10)],
            },
        );
    }
    out
}

/// Source `buysell.txt` shop IDs merged into Kỳ Trân Các (`shop_id = 0`).
pub const KTC_SOURCE_SHOPS: &[i32] = &[93, 142, 94];

/// `KForbitItemBase::LoadFromFile` (`0x0806d0e0`) đọc `settings/forbititem.ini`.
/// Thiếu khóa số thì mặc định 0, riêng `Level` mặc định -1. Có `*Type2 > *Type` thì bật khoảng.
pub fn load_forbit_item_rules(root: &DataRoot) -> Vec<ForbitItemRule> {
    let Ok(txt) = root.read_text(r"\settings\forbititem.ini") else {
        return Vec::new();
    };
    parse_forbit_item_rules(&txt)
}

pub fn parse_forbit_item_rules(txt: &str) -> Vec<ForbitItemRule> {
    let ini = IniFile::parse(txt);
    let count = ini.get_int("Info", "Count", 0).max(0);
    let mut rules = Vec::new();
    for i in 0..count {
        let sec = format!("Item_{i}");
        if ini.get(&sec, "Genre").is_none()
            || ini.get(&sec, "Quality").is_none()
            || ini.get(&sec, "ParticulType").is_none()
            || ini.get(&sec, "DetailType").is_none()
        {
            continue;
        }
        let genre = ini.get_int(&sec, "Genre", 0);
        if !(0..=7).contains(&genre) {
            continue;
        }
        let particular = ini.get_int(&sec, "ParticulType", 0);
        let particular2 = ini.get_int(&sec, "ParticulType2", 0);
        let detail = ini.get_int(&sec, "DetailType", 0);
        let detail2 = ini.get_int(&sec, "DetailType2", 0);
        rules.push(ForbitItemRule {
            genre,
            detail,
            detail2,
            particular,
            particular2,
            quality: ini.get_int(&sec, "Quality", 0),
            level: ini.get_int(&sec, "Level", -1),
            particular_range: particular != -1 && particular < particular2,
            detail_range: detail != -1 && detail < detail2,
            forbit_sell: ini.get_int(&sec, "ForbitSell", 0) != 0,
        });
    }
    rules
}

pub fn load_repair_params(root: &DataRoot) -> RepairParams {
        let mut out = RepairParams::default();
        let Ok(bytes) = root.read(r"\settings\item\ABradeRate.ini") else {
            return out;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut in_repair = false;
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                in_repair = line[1..line.len() - 1].eq_ignore_ascii_case("Repair");
                continue;
            }
            if in_repair {
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim();
                    if let Ok(n) = v.trim().parse::<i32>() {
                        if k.eq_ignore_ascii_case("ItemPriceScale") {
                            out.price_scale = n;
                        } else if k.eq_ignore_ascii_case("MagicPriceScale") {
                            out.magic_scale = n;
                        }
                    }
                }
            }
        }
        out
    }


pub fn parse_drop_rate_table(txt: &str) -> Option<DropRateTable> {
        let ini = IniFile::parse(txt);
        let count = ini.get_int("Main", "Count", 0);
        if count <= 0 {
            return None;
        }
        let rand_range = ini.get_int("Main", "RandRange", 0).max(1);
        let magic_rate = ini.get_int("Main", "MagicRate", 3).max(1);
        let money_rate = ini.get_int("Main", "MoneyRate", 20).max(0);
        let money_scale = ini.get_int("Main", "MoneyScale", 50).max(1);
        let min_item_level = ini.get_int("Main", "MinItemLevel", 1).max(1);
        let max_item_level = ini.get_int("Main", "MaxItemLevel", 10).max(min_item_level);
        let min_item_level_scale = ini.get_int("Main", "MinItemLevelScale", 20).max(1);
        let max_item_level_scale = ini.get_int("Main", "MaxItemLevelScale", 10).max(1);

        let mut items = Vec::with_capacity(count as usize);
        for i in 1..=count {
            let sec = i.to_string();
            let rate = ini.get_int(&sec, "RandRate", 0);
            if rate <= 0 {
                continue;
            }
            let genre = ini.get_int(&sec, "Genre", 0).clamp(0, 255) as u8;
            let detail = ini.get_int(&sec, "Detail", 0).clamp(0, u16::MAX as i32) as u16;
            let particular = ini.get_int(&sec, "Particular", 0).clamp(0, u16::MAX as i32) as u16;
            items.push(DropItemParam {
                genre,
                detail,
                particular,
                rate,
            });
        }
        if items.is_empty() {
            return None;
        }
        Some(DropRateTable {
            rand_range,
            magic_rate,
            money_rate,
            money_scale,
            min_item_level,
            max_item_level,
            min_item_level_scale,
            max_item_level_scale,
            items,
        })
    }


pub fn parse_enchase_row(line: &str) -> Option<EnchaseRow> {
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        let num = |i: usize| cols.get(i).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
        Some(EnchaseRow {
            attr_id: cols.get(4)?.parse().ok()?,
            is_prefix: num(1) == 1,
            level: num(3) as i32,
            p1: (num(5) as i32, num(6) as i32),
            p3: (num(9) as i32, num(10) as i32),
            equip_value: std::array::from_fn(|i| num(12 + i)),
            series_value: std::array::from_fn(|i| num(31 + i) as i32),
        })
    }



pub fn load_item_catalog(root: &DataRoot) -> ItemCatalog {
        const FILES: &[(&str, u8)] = &[
            (r"\settings\item\meleeweapon.txt", 0),
            (r"\settings\item\rangeweapon.txt", 1),
            (r"\settings\item\armor.txt", 2),
            (r"\settings\item\ring.txt", 3),
            (r"\settings\item\amulet.txt", 4),
            (r"\settings\item\boot.txt", 5),
            (r"\settings\item\belt.txt", 6),
            (r"\settings\item\helm.txt", 7),
            (r"\settings\item\cuff.txt", 8),
            (r"\settings\item\pendant.txt", 9),
            (r"\settings\item\horse.txt", 10),
        ];

        let mut templates = Vec::new();
        for &(vpath, default_detail) in FILES {
            let Ok(txt) = root.read_text(vpath) else { continue };
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let name = tab.get(row, "名称").unwrap_or("").trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let detail = tab.get_int(row, "具体类别", default_detail as i32).clamp(0, 10) as u8;
                let particular = tab.get_int(row, "详细类别", 0).clamp(0, 255) as u8;
                let level = tab.get_int(row, "等级", 1).clamp(1, 10);
                let price = tab.get_int(row, "价格", 100).max(1);
                let icon = tab.get(row, "动画文件名").unwrap_or("").trim().to_string();
                let obj_idx = tab.get_int(row, "对应物件索引", 22).max(1);

                let mut min_dmg_range = (0i32, 0i32);
                let mut max_dmg_range = (0i32, 0i32);
                let mut defense_range = (0i32, 0i32);
                let mut max_durability_range = (0i32, 0i32);
                let mut attack_rating_pct_range = (0i32, 0i32);
                let mut base_attribs = Vec::new();
                let parse_attr_val = |col: &str, default: i32| -> i32 {
                    tab.get(row, col)
                        .map(|s| s.trim().trim_end_matches('%').trim())
                        .and_then(|s| s.parse::<i32>().ok())
                        .unwrap_or(default)
                };
                for i in 1..=7 {
                    let ty = tab.get_int(row, &format!("基础属性{i}类型"), 0);
                    let vmin = parse_attr_val(&format!("基础属性{i}最小值"), 0);
                    let vmax = parse_attr_val(&format!("基础属性{i}最大值"), vmin).max(vmin);
                    match ty {
                        28 => {
                            min_dmg_range.0 += vmin.max(0);
                            min_dmg_range.1 += vmax.max(0);
                        }
                        29 => {
                            max_dmg_range.0 += vmin.max(0);
                            max_dmg_range.1 += vmax.max(0);
                        }
                        30 => {
                            defense_range.0 += vmin.max(0);
                            defense_range.1 += vmax.max(0);
                        }
                        31 => {
                            max_durability_range.0 += vmin.max(0);
                            max_durability_range.1 += vmax.max(0);
                        }
                        167 => {
                            attack_rating_pct_range.0 += vmin;
                            attack_rating_pct_range.1 += vmax;
                        }
                        // SHXT horse / equip base attributes (skip post-SHXT 233/241/243).
                        85 | 88 | 93 | 111 | 114 | 150 => {
                            if vmin != 0 || vmax != 0 {
                                base_attribs.push((ty as u16, vmin, vmax));
                            }
                        }
                        _ => {}
                    }
                }
                let min_dmg = (min_dmg_range.0 + min_dmg_range.1) / 2;
                let mut max_dmg = (max_dmg_range.0 + max_dmg_range.1) / 2;
                let defense = (defense_range.0 + defense_range.1) / 2;
                let max_durability = (max_durability_range.0 + max_durability_range.1) / 2;
                let attack_rating_pct = (attack_rating_pct_range.0 + attack_rating_pct_range.1) / 2;
                if min_dmg > max_dmg {
                    max_dmg = min_dmg;
                }

                let mut req_level = None;
                let mut req_sex = None;
                let mut req_str = 0;
                let mut req_dex = 0;
                let mut req_vit = 0;
                let mut req_eng = 0;
                let mut req_series = None;
                let mut req_faction = None;
                for i in 1..=6 {
                    let ty = tab.get_int(row, &format!("需求属性{i}类型"), 0);
                    let v = tab.get_int(row, &format!("需求属性{i}数值"), -1);
                    match ty {
                        32 => req_str = v.max(0),
                        33 => req_dex = v.max(0),
                        34 => req_vit = v.max(0),
                        35 => req_eng = v.max(0),
                        36 => {
                            req_level = Some(v.max(1));
                        }
                        37 if (0..=4).contains(&v) => {
                            req_series = Some(v as u8);
                        }
                        38 if v == 0 || v == 1 => {
                            req_sex = Some(v as u8);
                        }
                        39 if (0..=9).contains(&v) => {
                            req_faction = Some(v as u8);
                        }
                        _ => {}
                    }
                }
                let req_level = req_level.unwrap_or_else(|| if level <= 1 { 1 } else { (level - 1) * 7 });
                let (def_w, def_h) = default_item_dims(ITEM_GENRE_EQUIP, detail as u16, particular as u16);
                let width = tab.get_int(row, "宽度", def_w as i32).clamp(1, BAG_GRID_W as i32) as u8;
                let height = tab.get_int(row, "高度", def_h as i32).clamp(1, BAG_GRID_H as i32) as u8;

                templates.push(ItemTemplate {
                    name,
                    detail,
                    particular,
                    level,
                    req_level,
                    req_sex,
                    req_str,
                    req_dex,
                    req_vit,
                    req_eng,
                    req_series,
                    req_faction,
                    price,
                    icon,
                    obj_idx,
                    min_dmg,
                    max_dmg,
                    defense,
                    attack_rating_pct,
                    min_dmg_range,
                    max_dmg_range,
                    defense_range,
                    max_durability_range,
                    attack_rating_pct_range,
                    base_attribs,
                    max_durability,
                    width,
                    height,
                });
            }
        }

        const RATE_COLS: [&str; 10] = [
            "近程武器",
            "暗器",
            "盔甲",
            "戒指",
            "项链",
            "靴子",
            "腰带",
            "头盔",
            "护腕",
            "腰坠",
        ];
        let mut magic_rows = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\item\magicattrib.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let attr_id = tab.get_int(row, "属性调整类别", 0);
                if attr_id <= 0 {
                    continue;
                }
                let is_prefix = tab.get_int(row, "是否前缀", 0) == 1;
                let series_req = tab
                    .get(row, "五行属性要求")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|&s| s < 5);
                let req_level = tab.get_int(row, "等级要求", 1).max(1);
                let min_val = tab.get_int(row, "参数1最小值", 0);
                let max_val = tab.get_int(row, "参数1最大值", min_val).max(min_val);
                let min_val2 = tab.get_int(row, "参数2最小值", 0);
                let max_val2 = tab.get_int(row, "参数2最大值", min_val2).max(min_val2);
                let min_val3 = tab.get_int(row, "参数3最小值", 0);
                let max_val3 = tab.get_int(row, "参数3最大值", min_val3).max(min_val3);
                let mut drop_rates = [0i32; 10];
                for (i, col) in RATE_COLS.iter().enumerate() {
                    drop_rates[i] = tab.get_int(row, col, 0).max(0);
                }
                if drop_rates.iter().all(|&r| r == 0) {
                    continue;
                }
                magic_rows.push(MagicAttrRow {
                    is_prefix,
                    series_req,
                    req_level,
                    attr_id: attr_id as u16,
                    min_val,
                    max_val,
                    min_val2,
                    max_val2,
                    min_val3,
                    max_val3,
                    drop_rates,
                });
            }
        }

        let mut potions = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\item\potion.txt") {
            let mut lines = txt.lines();
            if let Some(hdr_line) = lines.next() {
                let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
                let col_eq = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
                let col_prefix = |prefix: &str| hdr.iter().position(|h| h.starts_with(prefix));
                let c_name = col_eq("名称");
                let c_detail = col_eq("具体类别");
                let c_level = col_eq("等级");
                let c_price = col_eq("价格");
                let c_icon = col_eq("动画文件名");
                let c_obj = col_eq("对应物件索引");
                let c_desc = col_eq("说明文字");
                let eff_cols: Vec<(Option<usize>, Option<usize>, Option<usize>)> = (1..=5)
                    .map(|i| {
                        (
                            col_eq(&format!("药品属性{i}")),
                            col_eq(&format!("属性{i}数值")),
                            col_prefix(&format!("属性{i}时间")),
                        )
                    })
                    .collect();

                let cell_str = |cells: &[&str], idx: Option<usize>| -> String {
                    idx.and_then(|i| cells.get(i))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default()
                };
                let cell_i32 = |cells: &[&str], idx: Option<usize>| -> i32 {
                    idx.and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0)
                };

                for line in lines {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let cells: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
                    let name = cell_str(&cells, c_name);
                    if name.is_empty() {
                        continue;
                    }
                    let detail = cell_i32(&cells, c_detail).clamp(0, 10) as u8;
                    let level = cell_i32(&cells, c_level).max(1);
                    let price = cell_i32(&cells, c_price).max(1);
                    let icon = cell_str(&cells, c_icon);
                    let obj_idx = cell_i32(&cells, c_obj).max(1);
                    let desc = cell_str(&cells, c_desc);
                    let mut effects = Vec::new();
                    for &(ca, cv, ct) in &eff_cols {
                        let attr_id = cell_i32(&cells, ca);
                        let rate = cell_i32(&cells, cv);
                        let frames = cell_i32(&cells, ct);
                        if attr_id > 0 && rate > 0 {
                            effects.push(PotionEffect {
                                attr_id: attr_id as u16,
                                rate,
                                frames: frames.max(1),
                            });
                        }
                    }
                    potions.push(PotionTemplate {
                        name,
                        detail,
                        level,
                        price,
                        icon,
                        obj_idx,
                        desc,
                        effects,
                    });
                }
            }
        }

        let mut simple_items = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\item\TownPortal.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let name = tab.get(row, "名称").unwrap_or("").trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let genre = tab.get_int(row, "道具种类", ITEM_GENRE_TOWNPORTAL as i32).clamp(0, 255) as u8;
                let price = tab.get_int(row, "价格", 500).max(1);
                let icon = tab.get(row, "动画文件名").unwrap_or("").trim().to_string();
                let obj_idx = tab.get_int(row, "对应物件索引", 38).max(1);
                let width = tab.get_int(row, "宽度", 1).clamp(1, BAG_GRID_W as i32) as u8;
                let height = tab.get_int(row, "高度", 1).clamp(1, BAG_GRID_H as i32) as u8;
                let desc = tab.get(row, "说明文字").unwrap_or("").trim().to_string();
                simple_items.push(SimpleItemTemplate {
                    name,
                    genre,
                    detail: 0,
                    particular: 0,
                    price,
                    icon,
                    obj_idx,
                    width,
                    height,
                    desc,
                    stackable: false,
                    stack: StackRule::NONE,
                    script: String::new(),
                    quickbar_allowed: width < 2 && height < 2,
                });
            }
        }
        let quest_stacks = root
            .read_text(r"\settings\item\questkey_stack.txt")
            .ok()
            .map(|t| parse_item_stack_table(&t));
        if let Ok(txt) = root.read_text(r"\settings\item\questkey.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let name = tab.get(row, "名称").unwrap_or("").trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let genre = tab
                    .get(row, "ItemGenre")
                    .or_else(|| tab.get(row, "道具种类"))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(ITEM_GENRE_QUEST as i32)
                    .clamp(0, 255) as u8;
                let detail = tab
                    .get(row, "DetailType")
                    .or_else(|| tab.get(row, "具体类别"))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
                    .clamp(0, u16::MAX as i32) as u16;
                let particular = tab
                    .get(row, "ParticularType")
                    .or_else(|| tab.get(row, "详细类别"))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
                    .clamp(0, u16::MAX as i32) as u16;
                let price = tab.get_int(row, "价格", 0).max(0);
                let icon = tab.get(row, "动画文件名").unwrap_or("").trim().to_string();
                let obj_idx = tab.get_int(row, "对应物件索引", 41).max(1);
                let width = tab.get_int(row, "宽度", 1).clamp(1, BAG_GRID_W as i32) as u8;
                let height = tab.get_int(row, "高度", 1).clamp(1, BAG_GRID_H as i32) as u8;
                let desc = tab.get(row, "说明文字").unwrap_or("").trim().to_string();
                let data_idx = row - 1;
                let stack = match quest_stacks.as_ref() {
                    Some(map) => map.get(&data_idx).copied().unwrap_or(StackRule::NONE),
                    None => {
                        let m = tab.get_int(row, "物品最大叠放值", 0);
                        if m > 1 { StackRule::fixed(m.min(u16::MAX as i32) as u16) } else { StackRule::NONE }
                    }
                };
                simple_items.push(SimpleItemTemplate {
                    name,
                    genre,
                    detail,
                    particular,
                    price,
                    icon,
                    obj_idx,
                    width,
                    height,
                    desc,
                    stackable: stack.is_stackable(),
                    stack,
                    script: String::new(),
                    quickbar_allowed: false,
                });
            }
        }
        let magic_stacks = root
            .read_text(r"\settings\item\004\magicscript_stack.txt")
            .or_else(|_| root.read_text(r"\settings\item\magicscript_stack.txt"))
            .ok()
            .map(|t| parse_item_stack_table(&t));
        if let Ok(txt) = root
            .read_text(r"\settings\item\004\magicscript.txt")
            .or_else(|_| root.read_text(r"\settings\item\magicscript.txt"))
        {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let name = tab.get(row, "名称").unwrap_or("").trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let genre = tab
                    .get_int(row, "ItemGenre", ITEM_GENRE_MAGIC as i32)
                    .clamp(0, 255) as u8;
                let detail = tab.get_int(row, "DetailType", 0).clamp(0, u16::MAX as i32) as u16;
                let particular = tab
                    .get_int(row, "ParticularType", 0)
                    .clamp(0, u16::MAX as i32) as u16;
                let price = tab.get_int(row, "价格", 100).max(1);
                let icon = tab.get(row, "动画文件名").unwrap_or("").trim().to_string();
                let obj_idx = tab.get_int(row, "对应物件索引", 41).max(1);
                let width = tab.get_int(row, "宽度", 1).clamp(1, BAG_GRID_W as i32) as u8;
                let height = tab.get_int(row, "高度", 1).clamp(1, BAG_GRID_H as i32) as u8;
                let desc = tab.get(row, "说明文字").unwrap_or("").trim().to_string();
                let data_idx = row - 1;
                let stack = match magic_stacks.as_ref() {
                    Some(map) => map.get(&data_idx).copied().unwrap_or(StackRule::NONE),
                    None => {
                        if tab.get_int(row, "是否叠放", 0) > 0 {
                            StackRule::fixed(50)
                        } else {
                            StackRule::NONE
                        }
                    }
                };
                let script = tab
                    .get(row, "脚本名(参数1)")
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let quickbar_allowed = tab.get_int(row, "参数5(是否可放快捷栏)", 0) != 0;
                simple_items.push(SimpleItemTemplate {
                    name,
                    genre,
                    detail,
                    particular,
                    price,
                    icon,
                    obj_idx,
                    width,
                    height,
                    desc,
                    stackable: stack.is_stackable(),
                    stack,
                    script,
                    quickbar_allowed,
                });
            }
        }

        let mut goods = vec![ShopGoodSpec::default()];
        if let Ok(txt) = root.read_text(r"\settings\goods.txt") {
            for raw in txt.lines().skip(1) {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
                let goods_id = goods.len();
                let genre = cols.first().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                let detail = cols.get(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
                let particular = cols.get(2).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
                let series = cols.get(3).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                let level = cols.get(4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
                let silver_price = cols.get(5).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0).max(0);
                let coin_price = cols.get(7).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0).max(0);
                goods.push(ShopGoodSpec {
                    goods_id,
                    genre,
                    detail,
                    particular,
                    series,
                    level,
                    silver_price,
                    coin_price,
                });
            }
        }

        let mut shops = std::collections::HashMap::new();
        if let Ok(txt) = root.read_text(r"\settings\buysell.txt") {
            let mut shop_id: i32 = 0;
            for raw in txt.lines().skip(1) {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                shop_id += 1;
                let ids: Vec<usize> = line
                    .split('\t')
                    .filter_map(|c| c.trim().parse::<usize>().ok())
                    .filter(|&id| id > 0 && id < goods.len())
                    .collect();
                if !ids.is_empty() {
                    shops.insert(shop_id, ids);
                }
            }
        }
        // Kỳ Trân Các (`shop_id = 0`): merge classic KTC shops (93, 142, 94) deduplicated, payable in silver.
        let mut ktc_ids = Vec::new();
        let mut ktc_seen = std::collections::HashSet::new();
        for &src_shop in KTC_SOURCE_SHOPS {
            if let Some(ids) = shops.get(&src_shop) {
                for &id in ids {
                    if ktc_seen.insert(id) {
                        ktc_ids.push(id);
                    }
                }
            }
        }
        if !ktc_ids.is_empty() {
            shops.insert(0, ktc_ids);
        }

        let mut drop_rates = std::collections::HashMap::new();
        let mut map_normal_drop_rates = std::collections::HashMap::new();
        let mut drop_paths = vec![
            r"\settings\item\npcdroprate.ini".to_string(),
            r"\settings\item\armydroprate.ini".to_string(),
        ];
        if let Ok(maplist_txt) = root.read_text(r"\settings\MapList.ini") {
            for raw in maplist_txt.lines() {
                let line = raw.trim();
                if let Some((k, v)) = line.split_once('=') {
                    let k_trim = k.trim();
                    let v_trim = v.trim();
                    if v_trim.is_empty() {
                        continue;
                    }
                    if let Some(prefix) = k_trim
                        .strip_suffix("_NormalDropRate")
                        .or_else(|| k_trim.strip_suffix("_normaldroprate"))
                    {
                        if let Ok(world_id) = prefix.trim().parse::<i32>() {
                            let norm = jx_data::normalize(v_trim);
                            map_normal_drop_rates.insert(world_id, norm);
                            drop_paths.push(v_trim.to_string());
                        }
                    }
                }
            }
        }
        if let Ok(npc_txt) = root.read_text(r"\settings\NpcS.txt") {
            let tab = TabFile::parse(&npc_txt);
            for row in 2..=tab.height() {
                let df = tab.get(row, "DropRateFile").unwrap_or("").trim();
                if !df.is_empty() {
                    drop_paths.push(df.to_string());
                }
            }
        }
        let mut missing_drops = Vec::new();
        let mut empty_drops = Vec::new();
        for vpath in drop_paths {
            let key = jx_data::normalize(&vpath);
            if drop_rates.contains_key(&key) {
                continue;
            }
            match root.read_text(&vpath) {
                Ok(ini_txt) => match parse_drop_rate_table(&ini_txt) {
                    Some(table) => {
                        drop_rates.insert(key, table);
                    }
                    None => {
                        empty_drops.push(vpath);
                    }
                },
                Err(_) => {
                    missing_drops.push(vpath);
                }
            }
        }
        if !missing_drops.is_empty() {
            missing_drops.sort();
            missing_drops.dedup();
            eprintln!(
                "[WARN] missing droprate files ({}):",
                missing_drops.len()
            );
            for p in &missing_drops {
                eprintln!("  missing droprate: {p}");
            }
        }
        if !empty_drops.is_empty() {
            empty_drops.sort();
            empty_drops.dedup();
            eprintln!(
                "[WARN] empty/invalid droprate files ({}):",
                empty_drops.len()
            );
            for p in &empty_drops {
                eprintln!("  empty/invalid droprate: {p}");
            }
        }

        let mut gold_magic_rows = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\item\004\magicattrib_ge.txt") {
            for raw in txt.lines().skip(1) {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').collect();
                let attr_id = cols
                    .get(4)
                    .and_then(|s| s.trim().parse::<u16>().ok())
                    .unwrap_or(0);
                let p1_min = cols
                    .get(5)
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                let p1_max = cols
                    .get(6)
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(p1_min);
                let p3_min = cols
                    .get(9)
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                let p3_max = cols
                    .get(10)
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(p3_min);
                gold_magic_rows.push(GoldMagicRow {
                    attr_id,
                    p1_min,
                    p1_max,
                    p3_min,
                    p3_max,
                });
            }
        }

        // `ma_levels` is a row number, so a bad row makes the whole table unusable.
        let enchase_rows: Vec<EnchaseRow> = root
            .read_text(r"\settings\item\004\magicattriblevel.txt")
            .ok()
            .and_then(|txt| {
                txt.lines().skip(1).filter(|l| !l.trim().is_empty()).map(parse_enchase_row).collect()
            })
            .unwrap_or_default();

        let mut gold_equips = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\item\004\goldequip.txt") {
            for raw in txt.lines().skip(1) {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = line.split('\t').collect();
                if cols.len() < 53 {
                    continue;
                }
                let name = cols[0].trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let col_i32 = |i: usize, def: i32| -> i32 {
                    cols.get(i)
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(def)
                };
                let genre = col_i32(1, ITEM_GENRE_EQUIP as i32).clamp(0, 255) as u8;
                let detail = col_i32(2, 0).clamp(0, u16::MAX as i32) as u16;
                let particular = col_i32(3, 0).clamp(0, u16::MAX as i32) as u16;
                let icon = cols[4].trim().to_string();
                let obj_idx = col_i32(5, 22).max(1);
                let width = col_i32(6, 1).clamp(1, BAG_GRID_W as i32) as u8;
                let height = col_i32(7, 1).clamp(1, BAG_GRID_H as i32) as u8;
                let series = col_i32(9, 0).clamp(0, 4) as u8;
                let price = col_i32(10, 99999).max(1);
                let level = col_i32(11, 1).clamp(1, 10);

                let mut min_dmg = 0;
                let mut max_dmg = 0;
                let mut defense = 0;
                let mut max_durability = 0;
                let mut attack_rating_pct = 0;
                for s in 0..7 {
                    let ty = col_i32(13 + s * 3, 0);
                    if ty == 0 {
                        continue;
                    }
                    let vmin = col_i32(14 + s * 3, 0);
                    let vmax = col_i32(15 + s * 3, vmin);
                    let avg = (vmin + vmax) / 2;
                    match ty {
                        28 => min_dmg += avg.max(0),
                        29 => max_dmg += avg.max(0),
                        30 => defense += avg.max(0),
                        31 => max_durability += avg.max(0),
                        167 => attack_rating_pct += avg,
                        _ => {}
                    }
                }

                let mut req_level = 1;
                let mut req_sex = None;
                let mut req_str = 0;
                let mut req_dex = 0;
                let mut req_vit = 0;
                let mut req_eng = 0;
                let mut req_series = None;
                let mut req_faction = None;
                for s in 0..6 {
                    let ty = col_i32(34 + s * 2, 0);
                    if ty == 0 {
                        continue;
                    }
                    let val = col_i32(35 + s * 2, 0);
                    match ty {
                        32 => req_str = val.max(0),
                        33 => req_dex = val.max(0),
                        34 => req_vit = val.max(0),
                        35 => req_eng = val.max(0),
                        36 => req_level = val.max(1),
                        37 if (0..=4).contains(&val) => req_series = Some(val as u8),
                        38 if val == 0 || val == 1 => req_sex = Some(val as u8),
                        39 if (0..=9).contains(&val) => req_faction = Some(val as u8),
                        _ => {}
                    }
                }

                let mut magic_indices = [0i32; 6];
                for s in 0..6 {
                    magic_indices[s] = col_i32(46 + s, 0);
                }
                let set_id = col_i32(52, 0).clamp(0, u16::MAX as i32) as u16;
                let gold_id = (gold_equips.len() + 1) as u16;
                gold_equips.push(GoldEquipTemplate {
                    gold_id,
                    name,
                    genre,
                    detail,
                    particular,
                    icon,
                    obj_idx,
                    width,
                    height,
                    series,
                    price,
                    level,
                    min_dmg,
                    max_dmg,
                    defense,
                    max_durability,
                    attack_rating_pct,
                    req_level,
                    req_sex,
                    req_str,
                    req_dex,
                    req_vit,
                    req_eng,
                    req_series,
                    req_faction,
                    magic_indices,
                    set_id,
                    set_total: 0,
                });
            }
            let mut set_counts: std::collections::HashMap<u16, u8> = std::collections::HashMap::new();
            for ge in &gold_equips {
                if ge.set_id > 0 {
                    let entry = set_counts.entry(ge.set_id).or_insert(0);
                    *entry = entry.saturating_add(1);
                }
            }
            for ge in &mut gold_equips {
                if ge.set_id > 0 {
                    ge.set_total = *set_counts.get(&ge.set_id).unwrap_or(&0);
                }
            }
        }

        let mut obj_lifetimes = std::collections::HashMap::new();
        if let Ok(txt) = root.read_text(r"\settings\obj\ObjData.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let data_id = tab.get_int(row, "DataID", -1);
                let life = tab.get_int(row, "LifeTime", 0);
                if data_id >= 0 && life > 0 {
                    obj_lifetimes.insert(data_id, life as u64);
                }
            }
        }

        ItemCatalog {
            templates,
            magic_rows,
            gold_magic_rows,
            enchase_rows,
            gold_equips,
            potions,
            simple_items,
            goods,
            shops,
            drop_rates,
            map_normal_drop_rates,
            default_drop_key: jx_data::normalize(r"\settings\item\npcdroprate.ini"),
            obj_lifetimes,
            forbit_rules: load_forbit_item_rules(root),
        }
    }

    /// Returns `ObjData.txt` `LifeTime` (in 18 FPS ticks) for the given `obj_idx`,
    /// falling back to `DEFAULT_GROUND_LIFE_TICKS` (2400).

#[cfg(test)]
mod tests {
    use super::*;
    use jx_item::*;
    use std::path::Path;

    fn server_data() -> Option<DataRoot> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        DataRoot::open(path).ok()
    }

    #[test]
    fn parse_forbit_item_rules_reads_forbit_sell_and_ranges() {
        let rules = parse_forbit_item_rules(
            "[Info]\nCount=2\n\n[Item_0]\nGenre=0\nDetailType=430\nDetailType2=433\nQuality=1\nParticulType=1\n\n[Item_1]\nGenre=6\nDetailType=1\nParticulType=2279\nQuality=0\nForbitSell=1\n",
        );
        assert_eq!(rules.len(), 2);
        assert!(rules[0].detail_range);
        assert!(!rules[0].forbit_sell, "thiếu ForbitSell thì mặc định 0");
        assert_eq!(rules[0].level, -1);
        assert!(rules[1].forbit_sell);
        assert!(!rules[1].detail_range);
    }

    #[test]
    fn parse_item_stack_table_last_row_wins_and_reads_cmp_flags_1003() {
        let tbl = parse_item_stack_table(
            "idx\tmax\tlv\tser\tluck\tml1\tml2\tml3\tml4\tml5\tml6\n148\t10\t0\t0\t0\t0\t0\t0\t0\t0\t0\n148\t50\t1\t0\t0\t0\t0\t0\t0\t0\t0\n151\t50\t0\t1\t0\t1\t0\t0\t0\t0\t0\n",
        );
        assert_eq!(
            tbl.get(&148),
            Some(&StackRule {
                max_stack: 50,
                cmp_level: true,
                cmp_series: false,
                cmp_magic_levels: [false; 6],
            })
        );
        assert_eq!(
            tbl.get(&151),
            Some(&StackRule {
                max_stack: 50,
                cmp_level: false,
                cmp_series: true,
                cmp_magic_levels: [true, false, false, false, false, false],
            })
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn catalog_stacking_matches_original_stack_tables_1003() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);

        // Potions and TownPortal are non-stackable (`bStack = 0`).
        let pot = cat.make_potion(1, 0, 1, 5).expect("potion");
        assert!(!pot.is_stackable());
        assert_eq!(pot.max_stack(), 1);
        assert_eq!(pot.count, 1);

        let (tp, _) = cat.make_good_instance(446, 2).expect("townportal");
        assert!(!tp.is_stackable());
        assert_eq!(tp.max_stack(), 1);

        // MagicScript in 004/magicscript_stack.txt: idx 197 (g=6 d=1 p=196) max=100;
        // SHXT ores (`is_ore()`, g=6 d=1 p=147 Huyền Tinh) stay non-stackable for enchase slots.
        let scroll = cat.make_lua_item(ITEM_GENRE_MAGIC, 1, 196, 1, 0, 3).expect("Mật đồ thần bí");
        assert!(scroll.is_stackable());
        assert_eq!(scroll.max_stack(), 100);

        let ht = cat.make_lua_item(ITEM_GENRE_MAGIC, 1, 147, 1, 0, 4).expect("Huyền Tinh");
        assert!(!ht.is_stackable());
        assert_eq!(ht.max_stack(), 1);

        // QuestKey in questkey_stack.txt: Tiền đồng (g=4 d=417 p=1) if present stacks.
        if let Some(coin) = cat.find_simple_item(ITEM_GENRE_QUEST, 417, 1) {
            assert!(coin.stack.is_stackable(), "questkey_stack.txt must enable stacking for Tiền đồng");
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn loads_real_jx_equipment_tables_covering_all_slots() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        assert!(cat.templates.len() >= 300, "loaded only {} templates", cat.templates.len());
        assert!(cat.magic_rows.len() >= 150, "loaded only {} magic rows", cat.magic_rows.len());
        for d in 0..=9u8 {
            assert!(
                cat.templates.iter().any(|t| t.detail == d),
                "missing detail type {d}"
            );
            assert!(!equip_slots_for_detail(d as u16).is_empty());
        }
        assert!(cat.templates.iter().any(|t| t.req_sex == Some(0)), "expected male-only items");
        assert!(cat.templates.iter().any(|t| t.req_sex == Some(1)), "expected female-only items");
        // Verify closed five-element generation cycle: Kim(0)->Thủy(2)->Mộc(1)->Hỏa(3)->Thổ(4)->Kim(0)
        for s in 0..5u8 {
            let src = accrued_by(s);
            assert!(accrues(src, s));
            for other in 0..5u8 {
                assert_eq!(accrues(other, s), other == src);
            }
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn rolls_money_and_equippable_lv1_drops() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        let mut saw_item = false;
        let mut saw_lv1_wearable = false;
        let mut saw_money = false;
        for seed in 1..=2000u64 {
            let cash = cat.roll_money_drop_from_file(None, 1, seed);
            if cash > 0 {
                saw_money = true;
            }
            if let Some(it) = cat.roll_equip_drop(1, seed as u32, seed) {
                saw_item = true;
                assert!(it.series < 5);
                assert!(it.req_level <= 10, "unexpected req_level {:?}", it);
                if it.req_level <= 5 {
                    saw_lv1_wearable = true;
                }
            }
        }
        assert!(
            saw_item && saw_lv1_wearable && saw_money,
            "expected money and equipment drops from SHXT 2006 npcdroprate.ini"
        );
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn money_drop_respects_money_rate_and_money_scale_from_ini() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        let mut zero_count = 0usize;
        let mut positive_count = 0usize;
        for seed in 1..=500u64 {
            let amt = cat.roll_money_drop_from_file(None, 25, seed);
            if amt == 0 {
                zero_count += 1;
            } else {
                positive_count += 1;
                assert!(amt >= 1, "positive money drop should be >= 1, got {amt}");
            }
        }
        assert!(zero_count > 0 && positive_count > 0, "expected mixed money drops per MoneyRate, got zero={zero_count} pos={positive_count}");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn loads_potions_from_potion_txt() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        assert!(cat.potions.len() >= 25, "expected at least 25 rows in potion.txt, got {}", cat.potions.len());
        assert!(cat.potions.iter().all(|p| p.price > 0 && !p.icon.is_empty()));

        let hp1 = cat.potion(0, 1).expect("Kim Sáng Tiểu");
        assert!(hp1.price > 0);
        assert!(!hp1.icon.is_empty());

        let y1 = cat.potion(2, 1).expect("Thừa Tiên Mật Tiểu");
        assert!(y1.price > 0);
        assert!(!y1.effects.is_empty());

        let y5 = cat.potion(2, 5).expect("Ngũ Hoa Ngọc Lộ Hoàn");
        assert!(y5.price > 0);
        assert!(!y5.icon.is_empty());
        assert!(!y5.effects.is_empty());
        let stack = cat.make_potion(500, 2, 5, 5).expect("make_potion");
        assert!(!stack.protocol_fields(0).is_empty());

        // Verify base attribute type 31 (durability) loads for melee/range/armor/helm/belt/boot/cuff
        for d in [0u8, 1, 2, 5, 6, 7, 8] {
            assert!(
                cat.templates.iter().any(|t| t.detail == d && t.max_durability > 0),
                "expected positive max_durability for detail {d}"
            );
        }

        // Verify data-driven buysell.txt + goods.txt resolution (SHXT 2006)
        assert!(cat.shop_contains(21, 2)); // 金创药（中）
        assert!(cat.shop_contains(23, 136)); // 蓑衣 (armor)
        assert!(cat.shop_contains(64, 226)); // 木簪 (helm)
        assert!(cat.shop_contains(23, 446)); // 土地符 (TownPortal)
        let (armor_it, armor_price) = cat.make_good_instance(136, 901).expect("make armor good 136");
        assert_eq!(armor_it.genre, ITEM_GENRE_EQUIP);
        assert_eq!(armor_it.detail, 2);
        assert_eq!(armor_price, 100);
        let (tp_it, tp_price) = cat.make_good_instance(446, 902).expect("make townportal good 446");
        assert_eq!(tp_it.genre, ITEM_GENRE_TOWNPORTAL);
        assert_eq!(tp_price, 500);
        assert_eq!(armor_it.sell_price(), 25); // 100 / 4
        assert_eq!(tp_it.sell_price(), 125); // 500 / 4
        let mut tp_stack = tp_it.clone();
        tp_stack.count = 4;
        assert_eq!(tp_stack.sell_price(), 500);
        assert!(tp_it.is_sellable(), "Thổ Địa Phù không có ForbitSell");
        assert!(!tp_it.forbit_sell);
        assert!(!cat.forbit_rules.is_empty(), "phải nạp forbititem.ini");

        let gold = cat.make_gold_equip_by_id(1, 903, 1).expect("gold equip 1");
        assert_eq!(gold.quality, 2);
        assert!(gold.is_sellable(), "Hoàng Kim ForbitSell=0 vẫn bán được");

        let mut forbidden = jx_item::ItemInstance {
            genre: ITEM_GENRE_MAGIC,
            detail: 1,
            particular: 2279,
            quality: 0,
            level: 1,
            price: 100,
            ..Default::default()
        };
        cat.stamp_forbit_sell(&mut forbidden);
        assert!(forbidden.forbit_sell, "forbititem.ini ParticulType=2279 ForbitSell=1");
        assert!(!forbidden.is_sellable());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn ktc_shop_zero_loads_magicscript_questkey_and_resolves_coin_as_silver() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        let ktc = cat.shops.get(&0).expect("shop 0 (Kỳ Trân Các) should exist");
        assert!(ktc.len() >= 50, "expected >=50 KTC items, got {}", ktc.len());
        // Every item in KTC must instantiate cleanly with positive silver price
        for (i, &gid) in ktc.iter().enumerate() {
            let (it, price) = cat
                .make_good_instance(gid, 1000 + i as u32)
                .unwrap_or_else(|| panic!("KTC good {gid} failed to instantiate"));
            assert!(!it.name.is_empty(), "empty name for KTC good {gid}");
            assert!(price > 0, "non-positive price for KTC good {gid}");
        }
        // Spot-check coin->silver (1 xu = 1 lượng) on Hồi thành phù (lớn) (gid=1457, 60 xu, particular=1083)
        // and Tinh Hồng Bảo Thạch (gid=557, 15 xu, detail=353)
        let (htp, htp_price) = cat.make_good_instance(1457, 2001).expect("gid 1457");
        assert_eq!(htp.genre, ITEM_GENRE_MAGIC);
        assert_eq!(htp.particular, 1083);
        assert_eq!(htp_price, 60 * KTC_COIN_TO_SILVER);

        let (thbt, thbt_price) = cat.make_good_instance(557, 2002).expect("gid 557");
        assert_eq!(thbt.genre, ITEM_GENRE_QUEST);
        assert_eq!(thbt.detail, 353);
        assert_eq!(thbt_price, 15 * KTC_COIN_TO_SILVER);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn map_normal_drop_rate_drops_fresh_meat_on_baling_world_53() {
        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let cat = load_item_catalog(&root);
        assert!(
            cat.map_normal_drop_rates.contains_key(&53),
            "MapList.ini should register 53_NormalDropRate"
        );
        assert_eq!(
            cat.item_script(ITEM_GENRE_MAGIC, 1, 392),
            Some(r"\script\item\collectmeat.lua")
        );
        assert!(
            cat.find_simple_item(ITEM_GENRE_QUEST, 951, 1).is_none(),
            "missing questkey Detail=951 must not fall back to Thúy Vũ Trâm"
        );
        let mut meat_drops = 0usize;
        for seed in 1u64..=400 {
            if let Some(it) = cat.roll_equip_drop_for_world(
                53,
                Some(r"\settings\item\npcdroprate.ini"),
                1,
                seed as u32,
                seed.wrapping_mul(0x9E37_79B9),
            ) {
                assert_ne!(
                    it.name, "Thúy Vũ Trâm",
                    "Tet event drops (951..955) must not drop or fall back to Thúy Vũ Trâm"
                );
                if it.genre == ITEM_GENRE_MAGIC && it.detail == 1 && it.particular == 392 {
                    meat_drops += 1;
                    assert_eq!(it.name, "Thịt tươi");
                }
            }
        }
        assert!(
            meat_drops > 20,
            "expected Thịt tươi (6,1,392) to drop regularly on world 53 via npcdroprate10.ini, got {meat_drops}/400"
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn magic_rate_one_rolls_blue_gear_on_world_53_and_lua_luck_works() {
        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let cat = load_item_catalog(&root);
        let mut white_eq = 0usize;
        let mut blue_eq = 0usize;
        let mut max_lines = 0usize;
        for seed in 1u64..=1200 {
            if let Some(it) = cat.roll_equip_drop_for_world(
                53,
                Some(r"\settings\item\npcdroprate.ini"),
                5,
                seed as u32,
                seed.wrapping_mul(0x517C_C1B7_2722_0A95),
            ) {
                if it.genre == ITEM_GENRE_EQUIP {
                    if it.magic.is_empty() {
                        assert_eq!(it.quality, 0);
                        white_eq += 1;
                    } else {
                        assert_eq!(it.quality, 1);
                        assert!(it.magic.len() <= 6);
                        blue_eq += 1;
                        max_lines = max_lines.max(it.magic.len());
                    }
                }
            }
        }
        assert!(
            blue_eq > 0 && white_eq > 0,
            "expected both blue and white gear on world 53 with MagicRate=1, got blue={blue_eq}, white={white_eq}"
        );
        assert!(
            max_lines >= 2,
            "expected multi-line blue gear on world 53, got max_lines={max_lines}"
        );

        // Lua AddItem(..., luck)
        let white_boot = cat
            .make_lua_item_with_luck(ITEM_GENRE_EQUIP, 5, 1, 1, 1, 0, 9001)
            .expect("white boot");
        assert_eq!(white_boot.quality, 0);
        assert!(white_boot.magic.is_empty());

        // Mirrors `jx_linux_y::_lua_NewItem` (`0x0812d650`): 6-arg `AddItem(..., luck)` passes
        // `nMagicLevel = [0; 6]`, so luck alone never creates magic lines or blue quality.
        let zboss_boot = cat
            .make_lua_item_with_luck(ITEM_GENRE_EQUIP, 5, 1, 1, 1, 20, 9002)
            .expect("zboss boot luck=20");
        assert_eq!(zboss_boot.quality, 0);
        assert!(zboss_boot.magic.is_empty());

        let amulet_60 = cat
            .make_lua_item_with_luck(ITEM_GENRE_EQUIP, 4, 1, 1, 1, 60, 9003)
            .expect("amulet luck=60");
        assert_eq!(amulet_60.quality, 0);
        assert!(amulet_60.magic.is_empty());

        let armor_255 = cat
            .make_lua_item_with_luck(ITEM_GENRE_EQUIP, 2, 0, 1, 2, 255, 9004)
            .expect("armor luck=255");
        assert_eq!(armor_255.quality, 0);
        assert!(armor_255.magic.is_empty());

        // Authentic JX1 AddItem(0, 2, 0, 1, 3, 255, 7) from Uworld1000_repair:
        // per `jx_linux_y::KItemGenerator::Gen_MagicAttrib`, `req_level <= 7` (no luck tier narrowing).
        let repair_armor = cat
            .make_lua_item_with_levels(ITEM_GENRE_EQUIP, 2, 0, 1, 3, 255, Some([7; 6]), 382)
            .expect("Uworld1000_repair armor");
        assert_eq!(repair_armor.quality, 1);
        assert_eq!(repair_armor.magic.len(), 6);
        assert_eq!(repair_armor.price, repair_armor.base_price);
        for &slot in &[0usize, 2, 4] {
            let m = &repair_armor.magic[slot];
            assert!(
                m.attr_id > 0 && m.val > 0,
                "expected valid prefix line at slot {slot}, got {m:?}"
            );
        }

        // Explicit 12-param stopping rule: [7, 7, 0, 0, 0, 0] stops after 2 lines
        let two_line = cat
            .make_lua_item_with_levels(ITEM_GENRE_EQUIP, 2, 0, 1, 3, 255, Some([7, 7, 0, 0, 0, 0]), 9005)
            .expect("2-line explicit levels");
        assert_eq!(two_line.magic.len(), 2);
        assert!(two_line.magic[0].attr_id > 0 && two_line.magic[0].val > 0);

        // Explicit [0; 6] produces a white item with 0 magic lines
        let zero_line = cat
            .make_lua_item_with_levels(ITEM_GENRE_EQUIP, 2, 0, 1, 3, 255, Some([0; 6]), 9006)
            .expect("0-line explicit levels");
        assert_eq!(zero_line.quality, 0);
        assert!(zero_line.magic.is_empty());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn gold_equip_004_loads_all_207_items_and_rolls_id_184_and_sect_weapon() {
        let root = DataRoot::open(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/server"),
        )
        .unwrap();
        let cat = load_item_catalog(&root);
        assert_eq!(cat.gold_equips.len(), 207);
        assert_eq!(cat.gold_magic_rows.len(), 415);

        // Verify 0 out-of-bounds magic indices across all 207 gold items
        for ge in &cat.gold_equips {
            for &idx in &ge.magic_indices {
                if idx > 0 {
                    assert!(
                        (idx as usize) <= cat.gold_magic_rows.len(),
                        "gold_id {} has OOB magic index {}",
                        ge.gold_id,
                        idx
                    );
                }
            }
        }

        // ID 184: Kim Phong Thiên Lý Thảo Thượng Phi (Vân Nhi reward)
        let boots = cat
            .make_gold_equip_by_id(184, 500, 12345)
            .expect("gold_id 184");
        assert_eq!(boots.name, "Kim Phong Thiên Lý Thảo Thượng Phi");
        assert_eq!(boots.quality, 2);
        assert_eq!(boots.detail, 5);
        assert_eq!(boots.series, 4);
        assert_eq!(boots.req_level, 30);
        assert_eq!(boots.defense, 140);
        assert_eq!(boots.max_durability, 75);
        assert_eq!(boots.durability, 75);
        assert_eq!(boots.gold_id, 184);
        assert_eq!(boots.gold_set_id, 36);
        assert_eq!(boots.gold_set_total, 9);
        assert_eq!(boots.magic.len(), 3);
        assert_eq!(boots.magic[0].attr_id, 85);
        assert!((120..=200).contains(&boots.magic[0].val));
        assert_eq!(boots.magic[1].attr_id, 105);
        assert!((5..=15).contains(&boots.magic[1].val));
        assert_eq!(boots.magic[2].attr_id, 111);
        assert!((20..=30).contains(&boots.magic[2].val));

        // ID 6: Phục Ma Tử Kim Côn (Shaolin weapon with base 167, req 32/39, magic 139 + param3)
        let staff = cat
            .make_gold_equip_by_id(6, 501, 67890)
            .expect("gold_id 6");
        assert_eq!(staff.quality, 2);
        assert_eq!(staff.detail, 0);
        assert_eq!(staff.attack_rating_pct, -10);
        assert_eq!(staff.req_faction, Some(0)); // Shaolin
        assert!(staff.req_str > 0);
        assert_eq!(staff.gold_set_id, 2);
        let fields = staff.protocol_fields(0);
        let own = fields.split(' ').nth(15).unwrap();
        assert_eq!(own.split(':').nth(17), Some("6"), "the client gets the gold id");
        assert_eq!(staff.gold_set_total, 5);
        assert!(
            staff.magic.iter().any(|m| m.attr_id == 139 && m.param3 > 0),
            "expected specific skill bonus (139 with param3 > 0) on gold_id 6: {:?}",
            staff.magic
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn purple_items_have_six_different_lines_that_fit() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        assert_eq!(cat.enchase_rows.len(), 480);
        for detail in [0u8, 1, 2, 5, 6, 7, 8] {
            for series in 0..5u8 {
                for uid in 1..40u32 {
                    let it = cat.roll_random_purple(detail, 10, series, true, uid).unwrap();
                    assert_eq!((it.quality, it.magic.len(), it.enchase_slots()), (QUALITY_PURPLE, 6, 6));
                    let attrs: std::collections::HashSet<u16> = it.magic.iter().map(|m| m.attr_id).collect();
                    assert_eq!(attrs.len(), 6, "{:?}", it.magic);
                    for (slot, (line, &lv)) in it.magic.iter().zip(&it.ma_levels).enumerate() {
                        let row = &cat.enchase_rows[lv as usize - 1];
                        assert_eq!(line.attr_id, row.attr_id);
                        assert_eq!(row.is_prefix, slot % 2 == 0);
                        assert!(row.fits(it.detail, it.particular, it.series));
                        assert!((row.p1.0..=row.p1.1).contains(&line.val), "{line:?} {row:?}");
                    }
                    // Only Kim and Mộc armour have fewer than three hidden lines.
                    if detail < 2 || series >= 2 {
                        assert_eq!(it.series, series);
                    } else {
                        assert!(it.series >= 2);
                    }
                }
                let empty = cat.roll_random_purple(detail, 10, series, false, 7).unwrap();
                assert_eq!((empty.quality, empty.series, empty.ma_levels), (QUALITY_PURPLE, series, [-1; 6]));
                assert!(empty.magic.is_empty());
                let fields = empty.protocol_fields(0);
                assert_eq!(fields.split(' ').nth(15).unwrap().split(':').nth(18), Some("6"));
            }
        }
        // Rings, necklaces, pendants and horses have no lines.
        for detail in [3u8, 4, 9, 10] {
            assert!(cat.roll_random_purple(detail, 10, 2, true, 1).is_none());
        }
        assert!(cat.roll_random_purple(10, 10, 2, false, 1).is_none());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn the_first_empty_slot_ends_the_lines_of_a_purple_item() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        let tpl = cat.templates.iter().find(|t| t.detail == 2).unwrap();
        let it = cat.build_purple(tpl, 2, [150, -1, 141, -1, 0, 0], 9, 1).unwrap();
        assert_eq!((it.magic.len(), it.enchase_slots()), (1, 4));
        assert_eq!(it.magic[0].attr_id, 85);
        assert!((180..=200).contains(&it.magic[0].val));
        assert!(cat.build_purple(tpl, 2, [481, 0, 0, 0, 0, 0], 9, 1).is_none(), "no such row");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn drop_ownership_money_series_medicine_and_lifetime_match_jx_linux_y() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);

        // ObjData.txt fallback and loaded values
        assert_eq!(cat.obj_lifetime(999_999), DEFAULT_GROUND_LIFE_TICKS);
        assert_eq!(OBJ_BELONG_TIME_TICKS, 600);

        // Money formula: (money_scale * npc_exp) / 100
        let (_, scale) = cat.money_drop_params_for_world(53, None);
        assert!(scale > 0);
        let amt = cat.roll_money_amount_for_world(53, None, 1000);
        assert_eq!(amt, (scale * 1000) / 100);
        assert_eq!(cat.roll_money_amount_for_world(53, None, 0), 0);

        // Equipment series inherits NPC series (0..=4)
        for s in 0..=4u8 {
            let mut found = false;
            for seed in 1..200u64 {
                if let Some(it) = cat.roll_equip_drop_for_world_with_luck_and_series(
                    53, None, 30, s, 0, seed as u32, seed * 31,
                ) {
                    if it.genre == ITEM_GENRE_EQUIP {
                        assert_eq!(it.series, s, "dropped equip should inherit NPC series {s}");
                        found = true;
                        break;
                    }
                }
            }
            assert!(found, "expected at least one equip drop for series {s}");
        }

        // Medicine drop (Genre=1) produces ITEM_GENRE_MEDICINE instead of None
        let med_file = Some(r"\settings\droprate\npcdroprate_boatthief.ini");
        let mut saw_med = false;
        for seed in 1..500u64 {
            if let Some(it) = cat.roll_equip_drop_for_world_with_luck_and_series(
                9999, med_file, 50, 2, 0, seed as u32, seed * 17,
            ) {
                if it.genre == ITEM_GENRE_MEDICINE {
                    saw_med = true;
                    break;
                }
            }
        }
        assert!(saw_med, "expected Genre=1 medicine drop from npcdroprate_boatthief.ini");
    }

    #[test]
    fn repair_rules_and_price_match_jx_linux_y() {
        let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
            .join("server");
        let params = if root_dir.exists() {
            let root = DataRoot::open(&root_dir).expect("open data/server");
            load_repair_params(&root)
        } else {
            RepairParams::default()
        };
        assert_eq!(params.price_scale, 50);
        assert_eq!(params.magic_scale, 16);

        let mut it = ItemInstance {
            uid: 1,
            name: "Kiếm".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 0,
            particular: 0,
            series: 0,
            level: 5,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 600,
            icon: String::new(),
            obj_idx: 0,
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 60,
            width: 1,
            height: 2,
            grid_x: u8::MAX,
            grid_y: u8::MAX,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 8,
            base_price: 200,
            magic: Vec::new(),
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };
        // (((200 * 50) / 100) * (60 - 30) / 60) * (16 + 8) / 16 = (100 * 30 / 60) * 24 / 16 = 50 * 24 / 16 = 75
        assert!(it.can_be_repaired());
        assert_eq!(it.repair_price(params), 75);

        // Full durability -> cannot repair
        it.durability = 60;
        assert!(!it.can_be_repaired());
        assert_eq!(it.repair_price(params), 0);

        // Indestructible (-1) -> cannot repair
        it.durability = -1;
        assert!(!it.can_be_repaired());

        // Mask (detail == 11) -> cannot repair per `jx_linux_y` `0x0806e9e0`
        it.durability = 10;
        it.detail = 11;
        assert!(!it.can_be_repaired());

        // Non-equipment -> cannot repair
        it.detail = 0;
        it.genre = ITEM_GENRE_MEDICINE;
        assert!(!it.can_be_repaired());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn issue_65_base_attribs_param3_prices_and_horse() {
        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let cat = load_item_catalog(&root);
        // 1. Weapon attack_rating_pct (attr 167) loaded from meleeweapon.txt
        let has_weapon_ar = cat
            .templates
            .iter()
            .any(|t| t.detail == 0 && t.attack_rating_pct_range != (0, 0));
        assert!(has_weapon_ar, "expected melee weapon with non-zero attack_rating_pct (167)");

        // 2. Horse base attributes loaded into ItemInstance::magic
        let horse_tpl = cat
            .templates
            .iter()
            .find(|t| t.detail == 10 && t.base_attribs.iter().any(|&(id, _, _)| id == 111))
            .expect("expected horse template with speed_pct (111)");
        let horse_item = ItemCatalog::build_equip_instance(horse_tpl, 0, Vec::new(), 1234);
        assert!(!horse_item.magic.is_empty(), "horse must carry its base attributes in magic");
        assert!(
            horse_item.magic.iter().any(|m| m.attr_id == 111),
            "horse should carry speed_pct (111)"
        );

        // 3. magicattrib.txt attr 126 loads param3 == 6 (WEAPON_ALL)
        let row_126 = cat
            .magic_rows
            .iter()
            .find(|m| m.attr_id == 126)
            .expect("expected attr 126 in magicattrib.txt");
        assert_eq!(row_126.min_val3, 6);
        assert_eq!(row_126.max_val3, 6);

        // 4. Quest key items default to price 0 (not 100)
        assert!(
            cat.simple_items
                .iter()
                .any(|s| s.genre == ITEM_GENRE_QUEST && s.price == 0),
            "expected at least one questkey item with price 0"
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn hydrate_empty_phien_vu_restores_only_the_exact_horse_template() {
        let Some(root) = server_data() else { return };
        let cat = load_item_catalog(&root);
        let tpl = cat
            .templates
            .iter()
            .find(|t| t.detail == 10 && t.particular == 7 && t.level == 10)
            .expect("Phiên Vũ template");
        assert_eq!(tpl.req_level, 150);
        assert_eq!(tpl.base_attribs.iter().map(|a| a.0).collect::<Vec<_>>(), vec![111, 93, 85, 150, 114]);
        let mut saved = ItemCatalog::build_equip_instance(tpl, 0, Vec::new(), 7);
        saved.magic.clear();
        cat.hydrate_item(&mut saved);
        assert_eq!(
            saved.magic.iter().map(|m| (m.attr_id, m.val)).collect::<Vec<_>>(),
            vec![(111, 100), (93, 1000), (85, 500), (150, 500), (114, 10)]
        );
        let existing = saved.magic.clone();
        cat.hydrate_item(&mut saved);
        assert_eq!(saved.magic, existing, "hydration must not overwrite persisted attributes");
    }
}
