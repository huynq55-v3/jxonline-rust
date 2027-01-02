//! NPC Shop & Buy/Sell/Repair confirmation UI extracted from `jx_features.rs` (#915).
//!
//! Uses `ui_kit::UiWindow` and `ui_kit::hit_test` / `ui_kit::hit_test_opt`.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::BitmapText;
use crate::chat_ui::ChatState;
use crate::files::Files;
use crate::hud_ui::{HudActions, InGameUiState, PlayerStats, PotionCatalog, UiBlocker};
use crate::item_face::{item_back, item_glow, spawn_item_back, spawn_item_ring, ItemFace, GRID_INSET};
use crate::ui_kit::{hit_test, hit_test_opt};
use crate::ui_manager::{HeldClickGuard, UiLayer, UiLayoutMetrics, UiPointerState, UiSurface, UiSurfaceKind};
use crate::window_drag::{MovableWindow, MovedWindows};
use crate::{Form, Net};

use crate::jx_features::TEXT_GOLD;


const SHOP_PAGE_SIZE: usize = 8;

#[derive(Clone, Debug)]
pub struct ShopEntryView {
    pub buy_key: String,
    pub name: String,
    pub subtitle: String,
    pub price: i32,
    pub icon_spr: Option<String>,
    pub stackable: bool,
    pub width: u8,
    pub height: u8,
    pub preview: crate::inv_ui::ClientItem,
}

#[derive(Clone, Default)]
struct EquipTemplateView {
    name: String,
    price: i32,
    icon: String,
    req_level: i32,
    req_str: i32,
    req_dex: i32,
    req_sex: Option<u8>,
    req_faction: Option<u8>,
    min_dmg: i32,
    max_dmg: i32,
    defense: i32,
    attack_rating_pct: i32,
    durability: i32,
    width: u8,
    height: u8,
}

#[derive(Resource, Default)]
pub struct ShopCatalog {
    /// `shop_id` (1-based line in `settings/buysell.txt`) -> entries resolved from `goods.txt` + `settings/item/*.txt`
    pub shops: std::collections::HashMap<i32, Vec<ShopEntryView>>,
}

fn series_label_vi(series: u8) -> &'static str {
    match series {
        0 => "Hệ Kim",
        1 => "Hệ Mộc",
        2 => "Hệ Thủy",
        3 => "Hệ Hỏa",
        4 => "Hệ Thổ",
        _ => "",
    }
}

impl ShopCatalog {
    pub fn load(files: &Files, potions: &PotionCatalog) -> Self {
        let mut shops = std::collections::HashMap::new();
        let Some(bs_txt) = files.text("settings/buysell.txt") else {
            return Self { shops };
        };
        let Some(g_txt) = files.text("settings/goods.txt") else {
            return Self { shops };
        };

        // Load equipment tables (`genre = 0`) keyed by `(detail, particular, level)`.
        let mut equips: HashMap<(u8, u8, i32), EquipTemplateView> = HashMap::new();
        const EQUIP_FILES: &[(&str, u8)] = &[
            ("settings/item/meleeweapon.txt", 0),
            ("settings/item/rangeweapon.txt", 1),
            ("settings/item/armor.txt", 2),
            ("settings/item/ring.txt", 3),
            ("settings/item/amulet.txt", 4),
            ("settings/item/boot.txt", 5),
            ("settings/item/belt.txt", 6),
            ("settings/item/helm.txt", 7),
            ("settings/item/cuff.txt", 8),
            ("settings/item/pendant.txt", 9),
            ("settings/item/horse.txt", 10),
        ];
        for &(path, default_detail) in EQUIP_FILES {
            let Some(txt) = files.text(path) else { continue };
            let mut it = txt.lines();
            let Some(hdr_line) = it.next() else { continue };
            let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
            let col = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
            let c_name = col("名称");
            let c_det = col("具体类别");
            let c_part = col("详细类别");
            let c_icon = col("动画文件名");
            let c_price = col("价格");
            let c_lv = col("等级");
            let c_w = col("宽度");
            let c_h = col("高度");
            let base_cols: Vec<(Option<usize>, Option<usize>, Option<usize>)> = (1..=7)
                .map(|i| {
                    (
                        col(&format!("基础属性{i}类型")),
                        col(&format!("基础属性{i}最小值")),
                        col(&format!("基础属性{i}最大值")),
                    )
                })
                .collect();
            let req_cols: Vec<(Option<usize>, Option<usize>)> = (1..=6)
                .map(|i| (col(&format!("需求属性{i}类型")), col(&format!("需求属性{i}数值"))))
                .collect();
            for raw in it {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cells: Vec<&str> = line.split('\t').collect();
                let name = c_name
                    .and_then(|i| cells.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let detail = c_det
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .unwrap_or(default_detail);
                let particular = c_part
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .unwrap_or(0);
                let level = c_lv
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(1);
                let price = c_price
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(100)
                    .max(1);
                let icon = c_icon
                    .and_then(|i| cells.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let mut min_dmg = 0i32;
                let mut max_dmg = 0i32;
                let mut defense = 0i32;
                let mut attack_rating_pct = 0i32;
                let mut durability = 0i32;
                for &(ct, cmin, cmax) in &base_cols {
                    let ty = ct
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0);
                    let vmin = cmin
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0);
                    let vmax = cmax
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(vmin);
                    let val = if vmax != 0 { vmax } else { vmin };
                    match ty {
                        28 => min_dmg = val,
                        29 => max_dmg = val,
                        30 => defense = val,
                        31 => durability = val.max(0),
                        167 => attack_rating_pct = val,
                        _ => {}
                    }
                }
                let mut req_level = if level <= 1 { 1 } else { (level - 1) * 7 };
                let mut req_str = 0i32;
                let mut req_dex = 0i32;
                let mut req_sex = None;
                let mut req_faction = None;
                for &(ct, cv) in &req_cols {
                    let ty = ct
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0);
                    let val = cv
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok());
                    if let Some(v) = val {
                        match ty {
                            32 => req_str = v.max(0),
                            33 => req_dex = v.max(0),
                            36 => req_level = v.max(1),
                            38 => req_sex = u8::try_from(v).ok().filter(|&s| s <= 1),
                            39 => req_faction = u8::try_from(v).ok(),
                            _ => {}
                        }
                    }
                }
                let width = c_w
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .filter(|&v| v > 0)
                    .unwrap_or(1)
                    .clamp(1, 6);
                let height = c_h
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .filter(|&v| v > 0)
                    .unwrap_or(1)
                    .clamp(1, 10);
                equips.entry((detail, particular, level)).or_insert(EquipTemplateView {
                    name,
                    price,
                    icon,
                    req_level,
                    req_str,
                    req_dex,
                    req_sex,
                    req_faction,
                    min_dmg,
                    max_dmg,
                    defense,
                    attack_rating_pct,
                    durability,
                    width,
                    height,
                });
            }
        }

        // Load simple items (`TownPortal.txt` genre=5, `questkey.txt` genre=4) keyed by `(genre, detail)`.
        let mut simples: HashMap<(u8, u16), (String, i32, String, String)> = HashMap::new();
        for &(path, def_genre, def_price) in &[
            ("settings/item/TownPortal.txt", 5u8, 500i32),
            ("settings/item/questkey.txt", 4u8, 100i32),
        ] {
            let Some(txt) = files.text(path) else { continue };
            let mut it = txt.lines();
            let Some(hdr_line) = it.next() else { continue };
            let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
            let col = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
            let c_name = col("名称");
            let c_genre = col("道具种类");
            let c_det = col("具体类别");
            let c_icon = col("动画文件名");
            let c_price = col("价格");
            let c_desc = col("说明文字");
            for raw in it {
                let line = raw.trim_end_matches('\r');
                if line.trim().is_empty() {
                    continue;
                }
                let cells: Vec<&str> = line.split('\t').collect();
                let name = c_name
                    .and_then(|i| cells.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let genre = c_genre
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .unwrap_or(def_genre);
                let detail = c_det
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<u16>().ok())
                    .unwrap_or(0);
                let price = c_price
                    .and_then(|i| cells.get(i))
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(def_price)
                    .max(1);
                let icon = c_icon
                    .and_then(|i| cells.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let desc = c_desc
                    .and_then(|i| cells.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                simples
                    .entry((genre, detail))
                    .or_insert((name, price, icon, desc));
            }
        }

        // Load `magicscript.txt` (genre=6) keyed by `(detail, particular)`.
        let mut magics: HashMap<(u16, u16), (String, i32, String, String, bool)> = HashMap::new();
        if let Some(txt) = files.text("settings/item/magicscript.txt") {
            let mut it = txt.lines();
            if let Some(hdr_line) = it.next() {
                let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
                let col = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
                let c_name = col("名称");
                let c_det = col("DetailType");
                let c_part = col("ParticularType");
                let c_icon = col("动画文件名");
                let c_price = col("价格");
                let c_desc = col("说明文字");
                let c_stack = col("是否叠放");
                for raw in it {
                    let line = raw.trim_end_matches('\r');
                    if line.trim().is_empty() {
                        continue;
                    }
                    let cells: Vec<&str> = line.split('\t').collect();
                    let name = c_name
                        .and_then(|i| cells.get(i))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    let detail = c_det
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<u16>().ok())
                        .unwrap_or(0);
                    let particular = c_part
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<u16>().ok())
                        .unwrap_or(0);
                    let price = c_price
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(100)
                        .max(1);
                    let icon = c_icon
                        .and_then(|i| cells.get(i))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default();
                    let desc = c_desc
                        .and_then(|i| cells.get(i))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default();
                    let stackable = c_stack
                        .and_then(|i| cells.get(i))
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0)
                        > 0;
                    magics
                        .entry((detail, particular))
                        .or_insert((name, price, icon, desc, stackable));
                }
            }
        }

        // `goods.txt`: 1-based item index -> (genre, detail, particular, series, level, silver_price, coin_price)
        const KTC_COIN_TO_SILVER: i32 = 1;
        const KTC_SOURCE_SHOPS: &[i32] = &[93, 142, 94];
        let resolve_price = |silver: i32, coin: i32, base: i32| -> i32 {
            if coin > 0 {
                coin.saturating_mul(KTC_COIN_TO_SILVER).max(1)
            } else if silver > 0 {
                silver
            } else {
                base.max(1)
            }
        };
        let mut goods_rows: Vec<(u8, u16, u16, u8, i32, i32, i32)> = vec![(0, 0, 0, 0, 0, 0, 0)];
        for raw in g_txt.lines().skip(1) {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
            let g = cols.first().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
            let d = cols.get(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            let p = cols.get(2).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            let s = cols.get(3).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
            let lv = cols.get(4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
            let silver = cols.get(5).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0).max(0);
            let coin = cols.get(7).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0).max(0);
            goods_rows.push((g, d, p, s, lv, silver, coin));
        }

        // `buysell.txt`: row 0 is header; each subsequent row defines a shop (`shop_id` = 1-based data row index)
        let mut shop_idx: i32 = 0;
        for raw in bs_txt.lines().skip(1) {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            shop_idx += 1;
            let mut entries = Vec::new();
            for cell in line.split('\t') {
                let Ok(g_id) = cell.trim().parse::<usize>() else {
                    continue;
                };
                let Some(&(genre, detail, part, series, level, silver, coin)) = goods_rows.get(g_id) else {
                    continue;
                };
                let buy_key = format!("good_{g_id}");
                match genre {
                    1 => {
                        if let Some(pot) = potions.0.get(&(detail as u8, level)) {
                            let name = crate::vi::item_name(&pot.name);
                            let price = resolve_price(silver, coin, pot.price);
                            let preview = crate::inv_ui::ClientItem {
                                uid: 0,
                                genre: 1,
                                count: 1,
                                price,
                                detail,
                                particular: part,
                                series,
                                level,
                                req_level: 0,
                                req_sex: None,
                                req_str: 0,
                                req_dex: 0,
                                req_faction: None,
                                quality: 0,
                                active_count: 0,
                                min_dmg: 0,
                                max_dmg: 0,
                                defense: 0,
                                attack_rating_pct: 0,
                                durability: 0,
                                max_durability: 0,
                                width: 1,
                                height: 1,
                                grid_x: 0,
                                grid_y: 0,
                                grid_tab: 0,
                                enchase_slots: 0,
                                gold_set_id: 0,
                                gold_set_total: 0,
                                gold_id: 0,
                                magic_level_sum: 0,
                                base_price: price,
                                magic: pot.effects.iter().map(|&(a, v, _)| (a, v)).collect(),
                                magic_times: pot.effects.iter().map(|&(_, _, t)| t).collect(),
                                icon: pot.icon.clone(),
                                name: name.clone(),
                                forbit_sell: false,
                                max_stack: 1,
                            };
                            entries.push(ShopEntryView {
                                buy_key,
                                name,
                                subtitle: pot.effect_summary(),
                                price,
                                icon_spr: Some(pot.icon.clone()),
                                stackable: true,
                                width: 1,
                                height: 1,
                                preview,
                            });
                        }
                    }
                    0 => {
                        if let (Ok(d8), Ok(p8)) = (u8::try_from(detail), u8::try_from(part)) {
                            if let Some(tpl) = equips.get(&(d8, p8, level)) {
                                let name = crate::vi::item_name(&tpl.name);
                                let price = resolve_price(silver, coin, tpl.price);
                                let s_lbl = series_label_vi(series);
                                let subtitle = if s_lbl.is_empty() {
                                    format!("Cấp {level} · Yêu cầu cấp {}", tpl.req_level)
                                } else {
                                    format!("Cấp {level} · {s_lbl} · Yêu cầu cấp {}", tpl.req_level)
                                };
                                let preview = crate::inv_ui::ClientItem {
                                    uid: 0,
                                    genre: 0,
                                    count: 1,
                                    price,
                                    detail,
                                    particular: part,
                                    series,
                                    level,
                                    req_level: tpl.req_level,
                                    req_sex: tpl.req_sex,
                                    req_str: tpl.req_str,
                                    req_dex: tpl.req_dex,
                                    req_faction: tpl.req_faction,
                                    quality: 0,
                                    active_count: 0,
                                    min_dmg: tpl.min_dmg,
                                    max_dmg: tpl.max_dmg,
                                    defense: tpl.defense,
                                    attack_rating_pct: tpl.attack_rating_pct,
                                    durability: tpl.durability,
                                    max_durability: tpl.durability,
                                    width: tpl.width,
                                    height: tpl.height,
                                    grid_x: 0,
                                    grid_y: 0,
                                    grid_tab: 0,
                                    enchase_slots: 0,
                                    gold_set_id: 0,
                                    gold_set_total: 0,
                                    gold_id: 0,
                                    magic_level_sum: 0,
                                    base_price: price,
                                    magic: Vec::new(),
                                    magic_times: Vec::new(),
                                    icon: tpl.icon.clone(),
                                    name: name.clone(),
                                    forbit_sell: false,
                                    max_stack: 1,
                                };
                                entries.push(ShopEntryView {
                                    buy_key,
                                    name,
                                    subtitle,
                                    price,
                                    icon_spr: (!tpl.icon.is_empty()).then(|| tpl.icon.clone()),
                                    stackable: false,
                                    width: tpl.width,
                                    height: tpl.height,
                                    preview,
                                });
                            }
                        }
                    }
                    4 | 5 => {
                        if let Some((raw_name, tpl_price, icon, desc)) =
                            simples.get(&(genre, detail)).or_else(|| simples.get(&(genre, 0)))
                        {
                            let name = crate::vi::item_name(raw_name);
                            let price = resolve_price(silver, coin, *tpl_price);
                            let subtitle = if genre == 5 {
                                "Dùng để hồi thành tức thì".to_string()
                            } else if !desc.is_empty() {
                                desc.chars().take(54).collect()
                            } else {
                                "Vật phẩm tạp hóa".to_string()
                            };
                            let preview = crate::inv_ui::ClientItem {
                                uid: 0,
                                genre,
                                count: 1,
                                price,
                                detail,
                                particular: part,
                                series,
                                level,
                                req_level: 0,
                                req_sex: None,
                                req_str: 0,
                                req_dex: 0,
                                req_faction: None,
                                quality: 0,
                                active_count: 0,
                                min_dmg: 0,
                                max_dmg: 0,
                                defense: 0,
                                attack_rating_pct: 0,
                                durability: 0,
                                max_durability: 0,
                                width: 1,
                                height: 1,
                                grid_x: 0,
                                grid_y: 0,
                                grid_tab: 0,
                                enchase_slots: 0,
                                gold_set_id: 0,
                                gold_set_total: 0,
                                gold_id: 0,
                                magic_level_sum: 0,
                                base_price: price,
                                magic: Vec::new(),
                                magic_times: Vec::new(),
                                icon: icon.clone(),
                                name: name.clone(),
                                forbit_sell: false,
                                max_stack: 1,
                            };
                            entries.push(ShopEntryView {
                                buy_key,
                                name,
                                subtitle,
                                price,
                                icon_spr: (!icon.is_empty()).then(|| icon.clone()),
                                stackable: genre == 5,
                                width: 1,
                                height: 1,
                                preview,
                            });
                        }
                    }
                    6 => {
                        if let Some((raw_name, tpl_price, icon, desc, stackable)) =
                            magics.get(&(detail, part))
                        {
                            let name = crate::vi::item_name(raw_name);
                            let price = resolve_price(silver, coin, *tpl_price);
                            let subtitle = if !desc.is_empty() {
                                desc.chars().take(54).collect()
                            } else {
                                "Kỳ Trân dị bảo".to_string()
                            };
                            let preview = crate::inv_ui::ClientItem {
                                uid: 0,
                                genre: 6,
                                count: 1,
                                price,
                                detail,
                                particular: part,
                                series,
                                level,
                                req_level: 0,
                                req_sex: None,
                                req_str: 0,
                                req_dex: 0,
                                req_faction: None,
                                quality: 0,
                                active_count: 0,
                                min_dmg: 0,
                                max_dmg: 0,
                                defense: 0,
                                attack_rating_pct: 0,
                                durability: 0,
                                max_durability: 0,
                                width: 1,
                                height: 1,
                                grid_x: 0,
                                grid_y: 0,
                                grid_tab: 0,
                                enchase_slots: 0,
                                gold_set_id: 0,
                                gold_set_total: 0,
                                gold_id: 0,
                                magic_level_sum: 0,
                                base_price: price,
                                magic: Vec::new(),
                                magic_times: Vec::new(),
                                icon: icon.clone(),
                                name: name.clone(),
                                forbit_sell: false,
                                max_stack: 1,
                            };
                            entries.push(ShopEntryView {
                                buy_key,
                                name,
                                subtitle,
                                price,
                                icon_spr: (!icon.is_empty()).then(|| icon.clone()),
                                stackable: *stackable,
                                width: 1,
                                height: 1,
                                preview,
                            });
                        }
                    }
                    _ => {}
                }
            }
            if !entries.is_empty() {
                shops.insert(shop_idx, entries);
            }
        }

        // Kỳ Trân Các (`shop_id = 0`): merge classic KTC shops (93, 142, 94) deduplicated, payable in silver.
        let mut ktc_entries = Vec::new();
        let mut ktc_seen = std::collections::HashSet::new();
        for &src_shop in KTC_SOURCE_SHOPS {
            if let Some(list) = shops.get(&src_shop) {
                for entry in list {
                    if ktc_seen.insert(entry.buy_key.clone()) {
                        ktc_entries.push(entry.clone());
                    }
                }
            }
        }
        if !ktc_entries.is_empty() {
            shops.insert(0, ktc_entries);
        }

        Self { shops }
    }
}

#[derive(Clone, Debug)]
pub enum ShopConfirmAction {
    Buy(String),
    Sell(u32),
    Repair(u32),
}

#[derive(Clone, Debug)]
pub struct ShopConfirmState {
    pub action: ShopConfirmAction,
    pub name: String,
    pub unit_price: i32,
    pub stackable: bool,
    pub qty: u16,
    pub input: String,
    pub max_qty: u16,
    pub sale_quote: Option<crate::inv_ui::ClientItem>,
}

impl ShopConfirmState {
    pub fn for_item(item: &crate::inv_ui::ClientItem, repair: bool) -> Self {
        let qty = if repair { 1 } else { item.count.max(1) };
        Self {
            action: if repair { ShopConfirmAction::Repair(item.uid) } else { ShopConfirmAction::Sell(item.uid) },
            name: item.name.clone(),
            unit_price: if repair { item.repair_price() } else { item.sell_price() },
            stackable: !repair && qty > 1, qty, input: qty.to_string(), max_qty: qty,
            sale_quote: (!repair).then(|| item.clone()),
        }
    }

    pub(crate) fn apply_keycodes(&mut self, keys: &ButtonInput<KeyCode>) -> crate::ui_kit::InputOutcome {
        let max_q = self.max_qty.max(1);
        let max_digits = max_q.to_string().len();
        let mut nf = crate::ui_kit::NumberField::new(0, i64::from(max_q))
            .with_raw(self.input.clone())
            .with_max_digits(max_digits);
        let outcome = nf.apply_keycodes(keys);
        if outcome == crate::ui_kit::InputOutcome::Changed {
            self.input = nf.raw.clone();
            self.qty = (nf.value() as u16).clamp(1, max_q);
        }
        outcome
    }

    pub(crate) fn step_qty(&mut self, delta: i32) {
        let max_q = self.max_qty.max(1);
        let mut nf = crate::ui_kit::NumberField::new(1, i64::from(max_q)).with_value(i64::from(self.qty));
        nf.step(i64::from(delta));
        self.qty = nf.value() as u16;
        self.input = self.qty.to_string();
    }

    pub(crate) fn selected_qty(&self) -> Option<u16> {
        if self.input.is_empty() || !self.input.bytes().all(|c| c.is_ascii_digit()) { return None; }
        let qty = self.input.parse::<u16>().ok()?;
        (qty > 0 && qty <= self.max_qty && qty == self.qty && (self.stackable || qty == 1)).then_some(qty)
    }

    pub(crate) fn total(&self) -> i64 {
        let Some(qty) = self.selected_qty() else { return 0; };
        match self.action {
            ShopConfirmAction::Buy(_) => i64::from(self.unit_price.max(1)) * i64::from(qty),
            ShopConfirmAction::Sell(_) => self.sale_quote.as_ref().map_or(0, |original| {
                let mut selected = original.clone();
                selected.count = qty;
                i64::from(selected.sell_price())
            }),
            ShopConfirmAction::Repair(_) => i64::from(self.unit_price.max(0)),
        }
    }

    pub(crate) fn command(&self, inv: &crate::inv_ui::InventoryState, sell_quantity_supported: bool) -> Option<String> {
        let qty = self.selected_qty()?;
        match &self.action {
            ShopConfirmAction::Buy(key) => {
                if qty > 99 { return None; }
                Some(if self.stackable && qty > 1 { format!("buy {key} {qty}") } else { format!("buy {key}") })
            }
            ShopConfirmAction::Sell(uid) => {
                let quote = self.sale_quote.as_ref()?;
                let current = inv.bag.iter().find(|i| i.uid == *uid)?;
                if !current.is_sellable() || current.count.max(1) != self.max_qty
                    || current.name != self.name || current.sell_price() != quote.sell_price()
                    || qty > current.count || (qty != self.max_qty && !sell_quantity_supported) { return None; }
                Some(if qty == self.max_qty { format!("sell {uid}") } else { format!("sell {uid} {qty}") })
            }
            ShopConfirmAction::Repair(uid) => inv.bag.iter().chain(inv.equipped.iter().flatten())
                .find(|i| i.uid == *uid).filter(|i| i.can_be_repaired() && i.repair_price() == self.unit_price)
                .map(|_| format!("repair {uid}")),
        }
    }
}

#[derive(Resource, Default)]
pub struct ShopState {
    pub open: bool,
    pub shop_id: i32,
    pub loaded_shop_id: i32,
    pub loaded_qty: u16,
    pub loaded_page: usize,
    pub loaded_sell_mode: bool,
    pub loaded_bag_sig: u64,
    pub qty: u16,
    pub page: usize,
    pub sell_mode: bool,
    pub repair_mode: bool,
    pub hovered_entry: Option<(i32, usize)>,
    pub confirm: Option<ShopConfirmState>,
    pub held_click: HeldClickGuard,
    pub sell_quantity_supported: bool,
}

impl ShopState {
    pub fn apply_open(&mut self, rest: &str) {
        let mut words = rest.split_whitespace();
        self.shop_id = words.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        self.sell_quantity_supported = words.any(|v| v == "sell_qty=1");
        self.confirm = None;
        self.loaded_shop_id = -1;
        self.open = true;
        self.qty = self.qty.max(1);
    }
    /// Kỳ Trân Các (shop 0) has its own window (`ktc_ui`).
    pub fn ktc_open(&self) -> bool {
        self.open && self.shop_id == 0
    }
}

#[derive(Component)]
pub struct ShopConfirmOverlay;

#[derive(Component)]
pub struct ShopConfirmNameText;

#[derive(Component)]
pub struct ShopConfirmQtyText;

#[derive(Component)]
pub struct ShopConfirmPriceText;

#[derive(Component)]
pub struct ShopConfirmHeading {
    buy: Handle<Image>,
    sell: Option<Handle<Image>>,
    repair: Option<Handle<Image>>,
}

#[derive(Component)]
pub struct ShopConfirmHint;

#[derive(Component)]
pub struct ShopConfirmBtnArt {
    pub btn: crate::shop_layout::ConfirmBtn,
    pub frames: Vec<Handle<Image>>,
}

#[derive(Component)]
pub struct ShopOverlay;

#[derive(Component)]
pub struct ShopItemsContainer;

#[derive(Component)]
pub struct ShopBtnArt {
    pub btn: crate::shop_layout::ShopBtn,
    pub frames: Vec<Handle<Image>>,
}

#[derive(Component)]
pub struct ShopModeBtn(pub bool);

#[derive(Component)]
pub struct ShopQtyStepBtn(pub i32);

#[derive(Component)]
pub struct ShopQtyPresetBtn(pub u16);

#[derive(Component)]
pub struct ShopPageBtn(pub i32);

#[derive(Component)]
pub struct ShopQtyLabel;

#[derive(Component)]
pub struct ShopBuyBtn {
    pub entry_index: usize,
    pub key: String,
    pub stackable: bool,
    pub label: String,
}

#[derive(Component)]
pub struct ShopSellBtn {
    pub uid: u32,
    pub label: String,
}

#[derive(Component)]
pub struct ShopSellWhiteBtn;

#[derive(Component)]
pub struct ShopRepairAllBtn;

#[derive(Component)]
pub struct ShopCloseBtn;

#[derive(bevy::ecs::system::SystemParam)]
pub struct ShopInputParams<'w> {
    chat: ResMut<'w, ChatState>,
    actions: ResMut<'w, HudActions>,
    shop: ResMut<'w, ShopState>,
    ui_state: ResMut<'w, InGameUiState>,
    catalog: Res<'w, ShopCatalog>,
    files: Res<'w, Files>,
    images: ResMut<'w, Assets<Image>>,
}

fn bag_signature(bag: &[crate::inv_ui::ClientItem]) -> u64 {
    let mut h: u64 = bag.len() as u64;
    for it in bag {
        h = h.wrapping_mul(31).wrapping_add(it.uid as u64);
        h = h.wrapping_mul(31).wrapping_add(it.count as u64);
    }
    h
}

fn spawn_shop_spr_btn<M: Component>(
    parent: &mut ChildSpawnerCommands,
    files: &Files,
    images: &mut Assets<Image>,
    btn: crate::shop_layout::ShopBtn,
    marker: M,
) {
    let sc = crate::bag_layout::SCALE;
    let spec = btn.spec();
    let frames = crate::ui::load_spr_frames(files, images, spec.path);
    let art = files.spr(spec.path).map_or((spec.w, spec.h), |s| (s.width as f32, s.height as f32));
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(spec.left * sc),
                top: Val::Px(spec.top * sc),
                width: Val::Px(spec.w * sc),
                height: Val::Px(spec.h * sc),
                ..default()
            },
            marker,
        ))
        .with_children(|area| {
            area.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(art.0 * sc),
                    height: Val::Px(art.1 * sc),
                    ..default()
                },
                frames.first().cloned().map(ImageNode::new).unwrap_or_default(),
                ShopBtnArt { btn, frames },
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn rebuild_shop_contents(
    commands: &mut Commands,
    container_entity: Entity,
    shop_id: i32,
    page_idx: usize,
    catalog: &ShopCatalog,
    files: &Files,
    images: &mut Assets<Image>,
) -> (usize, usize) {
    use crate::shop_layout::{pack_shop_pages, CELL};
    let sc = crate::bag_layout::SCALE;
    commands.entity(container_entity).despawn_related::<Children>();

    let entries: &[ShopEntryView] = catalog
        .shops
        .get(&shop_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let sizes: Vec<(u8, u8)> = entries
        .iter()
        .map(|it| (it.width.max(1), it.height.max(1)))
        .collect();
    let pages = pack_shop_pages(&sizes);
    let total = pages.len().max(1);
    let clamped = page_idx.min(total - 1);

    commands.entity(container_entity).with_children(|grid| {
        for pl in &pages[clamped] {
            let entry = &entries[pl.index];
            let label = format!("{} — {} lượng", entry.name, entry.price);
            grid.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pl.gx as f32 * CELL * sc),
                    top: Val::Px(pl.gy as f32 * CELL * sc),
                    width: Val::Px(pl.w as f32 * CELL * sc),
                    height: Val::Px(pl.h as f32 * CELL * sc),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    overflow: Overflow::clip(),
                    ..default()
                },
                ItemFace::default(),
                ShopBuyBtn {
                    entry_index: pl.index,
                    key: entry.buy_key.clone(),
                    stackable: entry.stackable,
                    label,
                },
            ))
            .with_children(|cell| {
                spawn_item_back(cell, GRID_INSET);
                if let Some(h) = entry.icon_spr.as_deref().and_then(|s| crate::ui::load_spr_frame(files, images, s, 0)) {
                    cell.spawn((
                        ImageNode::new(h),
                        Node {
                            width: Val::Px((pl.w as f32 * CELL - 2.0) * sc),
                            height: Val::Px((pl.h as f32 * CELL - 2.0) * sc),
                            ..default()
                        },
                    ));
                } else {
                    cell.spawn(BitmapText::label("?", 11.0, TEXT_GOLD));
                }
                spawn_item_ring(cell, GRID_INSET);
            });
        }
    });
    (total, clamped)
}

pub fn spawn_shop_ui(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
) {
    use crate::shop_layout::{
        ShopBtn, ITEM_BOX_H, ITEM_BOX_LEFT, ITEM_BOX_TOP, ITEM_BOX_W, SHOP_H, SHOP_IMG, SHOP_LEFT, SHOP_TOP, SHOP_W,
    };
    let sc = crate::bag_layout::SCALE;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SHOP_LEFT * sc),
                top: Val::Px(SHOP_TOP * sc),
                width: Val::Px(SHOP_W * sc),
                height: Val::Px(SHOP_H * sc),
                display: Display::None,
                ..default()
            },
            GlobalZIndex(UiLayer::DOCK_LEFT),
            UiSurface::new(UiSurfaceKind::ShopModal, UiLayer::DOCK_LEFT),
            UiBlocker,
            ShopOverlay,
        ))
        .with_children(|panel| {
            crate::inv_ui::spawn_spr_at(panel, files, images, SHOP_IMG, 0.0, 0.0);
            panel.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(ITEM_BOX_LEFT * sc),
                    top: Val::Px(ITEM_BOX_TOP * sc),
                    width: Val::Px(ITEM_BOX_W * sc),
                    height: Val::Px(ITEM_BOX_H * sc),
                    ..default()
                },
                ShopItemsContainer,
            ));

            spawn_shop_spr_btn(panel, files, images, ShopBtn::Buy, ShopModeBtn(false));
            spawn_shop_spr_btn(panel, files, images, ShopBtn::Sell, ShopModeBtn(true));
            spawn_shop_spr_btn(panel, files, images, ShopBtn::Repair, ShopRepairAllBtn);
            spawn_shop_spr_btn(panel, files, images, ShopBtn::PrevPage, ShopPageBtn(-1));
            spawn_shop_spr_btn(panel, files, images, ShopBtn::NextPage, ShopPageBtn(1));
            spawn_shop_spr_btn(panel, files, images, ShopBtn::Close, ShopCloseBtn);
        });
    spawn_shop_confirm_ui(commands, files, images);
}

fn rgb_u8((r, g, b): (u8, u8, u8)) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

fn spawn_shop_confirm_ui(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
) {
    use crate::shop_layout::{
        ConfirmBtn, CONFIRM_BUY_IMG, CONFIRM_BUY_POS, CONFIRM_CURRENCY_RECT,
        CONFIRM_CURRENCY_RGB, CONFIRM_H, CONFIRM_IMG, CONFIRM_NAME_RECT, CONFIRM_NAME_RGB,
        CONFIRM_PRICE_RECT, CONFIRM_PRICE_RGB, CONFIRM_QTY_RECT, CONFIRM_QTY_RGB, CONFIRM_W,
        CONFIRM_FONT, CONFIRM_NAME_BORDER_RGB,
    };
    let sc = crate::bag_layout::SCALE;
    let bg = crate::ui::load_spr_frame(files, images, CONFIRM_IMG, 0);
    let hdr = crate::ui::load_spr_frame(files, images, CONFIRM_BUY_IMG, 0);
    let original = crate::ui::Ini::load(files, "mai_mai_xac_nhan");
    let mut heading = |section: &str| original.find(section).and_then(|s| s.str("Image"))
        .and_then(|p| crate::ui::load_spr_frame(files, images, p, 0));
    let sell = heading("SaleImg");
    let repair = heading("RepairImg");
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(CONFIRM_W * sc),
                height: Val::Px(CONFIRM_H * sc),
                display: Display::None,
                ..default()
            },
            bg.map(ImageNode::new)
                .unwrap_or_else(|| ImageNode::solid_color(Color::srgba(0.11, 0.11, 0.10, 0.96))),
            GlobalZIndex(UiLayer::SHOP_CONFIRM),
            UiSurface::new(UiSurfaceKind::ShopConfirm, UiLayer::SHOP_CONFIRM),
            UiBlocker,
            ShopConfirmOverlay,
        ))
        .with_children(|p| {
            if let Some(h) = hdr {
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(CONFIRM_BUY_POS.0 * sc),
                        top: Val::Px(CONFIRM_BUY_POS.1 * sc),
                        ..default()
                    },
                    ImageNode::new(h.clone()),
                    ShopConfirmHeading { buy: h, sell, repair },
                ));
            }
            p.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(116.0 * sc),
                    width: Val::Px(CONFIRM_W * sc), height: Val::Px(15.0 * sc), ..default() },
                BitmapText::label("", 10.0 * sc, Color::srgb_u8(255, 210, 100)), ShopConfirmHint,
            ));
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CONFIRM_NAME_RECT.0 * sc),
                    top: Val::Px(CONFIRM_NAME_RECT.1 * sc),
                    width: Val::Px(CONFIRM_NAME_RECT.2 * sc),
                    height: Val::Px(CONFIRM_NAME_RECT.3 * sc),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(|t| {
                t.spawn((
                    BitmapText { border: rgb_u8(CONFIRM_NAME_BORDER_RGB), ..BitmapText::label("", CONFIRM_FONT * sc, rgb_u8(CONFIRM_NAME_RGB)) },
                    ShopConfirmNameText,
                ));
            });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CONFIRM_QTY_RECT.0 * sc),
                    top: Val::Px(CONFIRM_QTY_RECT.1 * sc),
                    width: Val::Px(CONFIRM_QTY_RECT.2 * sc),
                    height: Val::Px(CONFIRM_QTY_RECT.3 * sc),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|t| {
                t.spawn((
                    BitmapText::label("1", CONFIRM_FONT * sc, rgb_u8(CONFIRM_QTY_RGB)),
                    ShopConfirmQtyText,
                ));
            });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CONFIRM_PRICE_RECT.0 * sc),
                    top: Val::Px(CONFIRM_PRICE_RECT.1 * sc),
                    width: Val::Px(CONFIRM_PRICE_RECT.2 * sc),
                    height: Val::Px(CONFIRM_PRICE_RECT.3 * sc),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|t| {
                t.spawn((
                    BitmapText::label("0", CONFIRM_FONT * sc, rgb_u8(CONFIRM_PRICE_RGB)),
                    ShopConfirmPriceText,
                ));
            });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CONFIRM_CURRENCY_RECT.0 * sc),
                    top: Val::Px(CONFIRM_CURRENCY_RECT.1 * sc),
                    width: Val::Px(CONFIRM_CURRENCY_RECT.2 * sc),
                    height: Val::Px(CONFIRM_CURRENCY_RECT.3 * sc),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|t| {
                t.spawn(BitmapText::label("lượng", CONFIRM_FONT * sc, rgb_u8(CONFIRM_CURRENCY_RGB)));
            });

            for btn in ConfirmBtn::ALL {
                let spec = btn.spec();
                let mut frames = Vec::new();
                for f_idx in 0..3 {
                    if let Some(h) = crate::ui::load_spr_frame(files, images, spec.path, f_idx) {
                        frames.push(h);
                    }
                }
                let first = frames.first().cloned();
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(spec.left * sc),
                        top: Val::Px(spec.top * sc),
                        width: Val::Px(spec.w * sc),
                        height: Val::Px(spec.h * sc),
                        ..default()
                    },
                    first
                        .map(ImageNode::new)
                        .unwrap_or_else(|| ImageNode::solid_color(Color::srgba(0.25, 0.20, 0.12, 0.9))),
                    ShopConfirmBtnArt { btn, frames },
                ));
            }
        });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ShopUiQueries<'w, 's> {
    overlay_q: Query<'w, 's, &'static mut Node, (With<ShopOverlay>, Without<ShopItemsContainer>, Without<ShopModeBtn>, Without<ShopRepairAllBtn>)>,
    container_q: Query<'w, 's, Entity, With<ShopItemsContainer>>,
    btn_art_q: Query<'w, 's, (&'static ShopBtnArt, &'static mut ImageNode)>,
    close_q: Query<
        'w,
        's,
        (&'static ComputedNode, &'static UiGlobalTransform),
        (
            With<ShopCloseBtn>,
            Without<ShopModeBtn>,
            Without<ShopPageBtn>,
            Without<ShopBuyBtn>,
            Without<ShopRepairAllBtn>,
        ),
    >,
    mode_q: Query<
        'w,
        's,
        (&'static ShopModeBtn, &'static ComputedNode, &'static UiGlobalTransform),
        (
            Without<ShopOverlay>,
            Without<ShopItemsContainer>,
            Without<ShopCloseBtn>,
            Without<ShopPageBtn>,
            Without<ShopBuyBtn>,
            Without<ShopRepairAllBtn>,
        ),
    >,
    page_q: Query<
        'w,
        's,
        (&'static ShopPageBtn, &'static ComputedNode, &'static UiGlobalTransform),
        (
            Without<ShopCloseBtn>,
            Without<ShopModeBtn>,
            Without<ShopBuyBtn>,
            Without<ShopRepairAllBtn>,
        ),
    >,
    btns_q: Query<
        'w,
        's,
        (&'static ShopBuyBtn, &'static ComputedNode, &'static UiGlobalTransform, &'static mut ItemFace),
        (
            Without<ShopCloseBtn>,
            Without<ShopModeBtn>,
            Without<ShopPageBtn>,
            Without<ShopRepairAllBtn>,
        ),
    >,
    repair_mode_q: Query<
        'w,
        's,
        (&'static ComputedNode, &'static UiGlobalTransform),
        (
            With<ShopRepairAllBtn>,
            Without<ShopOverlay>,
            Without<ShopItemsContainer>,
            Without<ShopCloseBtn>,
            Without<ShopModeBtn>,
            Without<ShopPageBtn>,
            Without<ShopBuyBtn>,
        ),
    >,
}

pub fn update_shop_ui(
    mut commands: Commands,
    f: Res<Form>,
    mouse: Res<ButtonInput<MouseButton>>,
    stats: Res<PlayerStats>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut ui_pointer: ResMut<UiPointerState>,
    mut inp: ShopInputParams,
    mut q: ShopUiQueries,
    mut was_open: Local<bool>,
    mut cached_total_pages: Local<usize>,
) {
    use crate::shop_layout::ShopBtn;
    if !f.in_game {
        return;
    }
    if std::mem::take(&mut inp.actions.open_shop) {
        if inp.shop.open {
            inp.shop.open = false;
            inp.shop.sell_mode = false;
            inp.shop.repair_mode = false;
            inp.shop.hovered_entry = None;
            inp.shop.confirm = None;
            let _ = net.tx.send("shop_close".into());
            audio.play_ui(UiSound::WndOpenClose);
        } else if stats.fight_state != 0 {
            inp.chat.push_sys("Chỉ có thể mở Kỳ Trân Các trong thành hoặc thôn trấn (khu vực an toàn)!");
        } else {
            let _ = net.tx.send("ktc_open".into());
            audio.play_ui(UiSound::WndOpenClose);
        }
    }

    for mut n in &mut q.overlay_q {
        n.display = if inp.shop.open && !inp.shop.ktc_open() { Display::Flex } else { Display::None };
    }
    if !inp.shop.open || inp.shop.ktc_open() {
        inp.shop.sell_mode = false;
        inp.shop.repair_mode = false;
        inp.shop.hovered_entry = None;
        inp.shop.confirm = None;
        inp.shop.held_click.on_close();
        *was_open = false;
        return;
    }
    if !*was_open {
        inp.shop.held_click.on_open(mouse.pressed(MouseButton::Left));
        *was_open = true;
    }

    if inp.shop.qty == 0 {
        inp.shop.qty = 1;
    }
    if inp.shop.loaded_shop_id != inp.shop.shop_id {
        inp.shop.page = 0;
        inp.shop.sell_mode = false;
        inp.shop.repair_mode = false;
    }

    let confirm_open = inp.shop.confirm.is_some();
    let allow_ptr = !confirm_open && ui_pointer.allows(UiSurfaceKind::ShopModal);
    let cursor = if allow_ptr { ui_pointer.cursor_phys } else { None };
    let left_held = mouse.pressed(MouseButton::Left);
    let left_just_released = mouse.just_released(MouseButton::Left);
    let click_ready = inp.shop.held_click.allow_click(left_held, left_just_released);
    if !click_ready && left_just_released && !confirm_open {
        ui_pointer.consume_left();
    }
    let released = !confirm_open
        && click_ready
        && left_just_released
        && ui_pointer.allows_left(UiSurfaceKind::ShopModal);
    let right_released = allow_ptr
        && mouse.just_released(MouseButton::Right)
        && ui_pointer.allows_right(UiSurfaceKind::ShopModal);

    let close_hot = cursor.is_some_and(|pt| {
        q.close_q.iter().any(|(cn, tf)| hit_test(cn, tf, pt))
    });
    if released && close_hot {
        inp.shop.open = false;
        inp.shop.sell_mode = false;
        inp.shop.repair_mode = false;
        inp.shop.hovered_entry = None;
        inp.shop.confirm = None;
        ui_pointer.consume_left();
        let _ = net.tx.send("shop_close".into());
        audio.play_ui(UiSound::WndOpenClose);
        return;
    }

    let mut dirty = false;
    let mut buy_hot = false;
    let mut sell_hot = false;
    for (mbtn, cn, tf) in &q.mode_q {
        let hot = hit_test_opt(cursor, cn, tf);
        if mbtn.0 {
            sell_hot = hot;
        } else {
            buy_hot = hot;
        }
        if hot && released {
            if mbtn.0 {
                // Authentic `UiShop`: toggle Sell cursor mode (do NOT replace shop grid!)
                inp.shop.sell_mode = !inp.shop.sell_mode;
                inp.shop.repair_mode = false;
                if inp.shop.sell_mode {
                    inp.ui_state.inventory_open = true;
                }
            } else {
                // Back to Buy mode
                inp.shop.sell_mode = false;
                inp.shop.repair_mode = false;
            }
            ui_pointer.consume_left();
            audio.play_ui(UiSound::WndOpenClose);
        }
    }

    let mut repair_hot = false;
    for (cn, tf) in &q.repair_mode_q {
        if hit_test_opt(cursor, cn, tf) {
            repair_hot = true;
        }
    }
    if released && repair_hot {
        // Authentic `UiShop`: toggle Repair mode and open character Equipment window + Bag
        inp.shop.repair_mode = !inp.shop.repair_mode;
        inp.shop.sell_mode = false;
        if inp.shop.repair_mode {
            inp.ui_state.status_open = true;
            inp.ui_state.inventory_open = true;
        }
        ui_pointer.consume_left();
        audio.play_ui(UiSound::WndOpenClose);
    }

    let total_pages = (*cached_total_pages).max(1);
    let mut prev_hot = false;
    let mut next_hot = false;
    for (pbtn, cn, tf) in &mut q.page_q {
        let hot = hit_test_opt(cursor, cn, tf);
        if pbtn.0 < 0 {
            prev_hot = hot;
        } else {
            next_hot = hot;
        }
        if hot && released {
            let next_page = (inp.shop.page as i32 + pbtn.0).clamp(0, total_pages as i32 - 1) as usize;
            if next_page != inp.shop.page {
                inp.shop.page = next_page;
                dirty = true;
            }
            ui_pointer.consume_left();
            audio.play_ui(UiSound::WndOpenClose);
        }
    }

    let buy_active = !inp.shop.sell_mode && !inp.shop.repair_mode;
    for (art, mut img) in &mut q.btn_art_q {
        let idx = match art.btn {
            ShopBtn::Buy => if buy_active || (buy_hot && left_held) { 1 } else { 0 },
            ShopBtn::Sell => if inp.shop.sell_mode || (sell_hot && left_held) { 1 } else { 0 },
            ShopBtn::Repair => if inp.shop.repair_mode || (repair_hot && left_held) { 1 } else { 0 },
            ShopBtn::PrevPage => if prev_hot && left_held { 1 } else if prev_hot && art.frames.len() > 2 { 2 } else { 0 },
            ShopBtn::NextPage => if next_hot && left_held { 1 } else if next_hot && art.frames.len() > 2 { 2 } else { 0 },
            ShopBtn::Close => if close_hot && left_held { 1 } else if close_hot && art.frames.len() > 2 { 2 } else { 0 },
        };
        if let Some(h) = art.frames.get(idx).or_else(|| art.frames.first()) {
            img.image = h.clone();
        }
    }

    let mut rebuilt = false;
    if inp.shop.loaded_shop_id != inp.shop.shop_id
        || inp.shop.loaded_page != inp.shop.page
        || dirty
    {
        if let Ok(container_ent) = q.container_q.single() {
            let (tp, cp) = rebuild_shop_contents(
                &mut commands,
                container_ent,
                inp.shop.shop_id,
                inp.shop.page,
                &inp.catalog,
                &inp.files,
                &mut inp.images,
            );
            *cached_total_pages = tp;
            inp.shop.page = cp;
            inp.shop.loaded_shop_id = inp.shop.shop_id;
            inp.shop.loaded_qty = inp.shop.qty;
            inp.shop.loaded_page = cp;
            rebuilt = true;
        }
    }

    let mut hovered_entry: Option<(i32, usize)> = None;
    if !rebuilt {
        let shop_id = inp.shop.shop_id;
        for (btn, cn, tf, mut face) in &mut q.btns_q {
            let hot = hit_test_opt(cursor, cn, tf);
            if let Some(entry) = inp.catalog.shops.get(&shop_id).and_then(|v| v.get(btn.entry_index)) {
                let back = item_back(&entry.preview, &stats, hot);
                face.set_if_neq(ItemFace { back, glow: item_glow(&entry.preview) });
            }
            if hot {
                hovered_entry = Some((shop_id, btn.entry_index));
                if buy_active && (released || right_released) {
                    if released {
                        ui_pointer.consume_left();
                    } else {
                        ui_pointer.consume_right();
                    }
                    if let Some(entry) = inp
                        .catalog
                        .shops
                        .get(&inp.shop.shop_id)
                        .and_then(|v| v.get(btn.entry_index))
                    {
                        let init_qty = 1u16;
                        inp.shop.confirm = Some(ShopConfirmState {
                            action: ShopConfirmAction::Buy(entry.buy_key.clone()),
                            name: entry.name.clone(),
                            unit_price: entry.price,
                            stackable: entry.stackable,
                            qty: init_qty,
                            input: init_qty.to_string(),
                            max_qty: 99,
                            sale_quote: None,
                        });
                        audio.play_ui(UiSound::WndOpenClose);
                    }
                }
            }
        }
    }
    inp.shop.hovered_entry = hovered_entry;
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ShopConfirmQueries<'w, 's> {
    hint_q: Query<'w, 's, &'static mut BitmapText, (With<ShopConfirmHint>, Without<ShopConfirmNameText>, Without<ShopConfirmQtyText>, Without<ShopConfirmPriceText>)>,
    heading_q: Query<'w, 's, (&'static ShopConfirmHeading, &'static mut ImageNode), Without<ShopConfirmBtnArt>>,
    overlay_q: Query<'w, 's, &'static mut Node, (With<ShopConfirmOverlay>, Without<ShopConfirmBtnArt>)>,
    name_q: Query<
        'w,
        's,
        &'static mut BitmapText,
        (
            With<ShopConfirmNameText>,
            Without<ShopConfirmQtyText>,
            Without<ShopConfirmPriceText>,
            Without<ShopConfirmHint>,
        ),
    >,
    qty_q: Query<
        'w,
        's,
        &'static mut BitmapText,
        (
            With<ShopConfirmQtyText>,
            Without<ShopConfirmNameText>,
            Without<ShopConfirmPriceText>,
            Without<ShopConfirmHint>,
        ),
    >,
    price_q: Query<
        'w,
        's,
        &'static mut BitmapText,
        (
            With<ShopConfirmPriceText>,
            Without<ShopConfirmNameText>,
            Without<ShopConfirmQtyText>,
            Without<ShopConfirmHint>,
        ),
    >,
    btn_q: Query<
        'w,
        's,
        (
            &'static ShopConfirmBtnArt,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut ImageNode,
            &'static mut Node,
        ),
        Without<ShopConfirmOverlay>,
    >,
}

/// Authentic SHXT 2006 `mai_mai_xac_nhan.ini` quantity & confirmation popup when buying an item.
pub fn update_shop_confirm_ui(
    f: Res<Form>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    stats: Res<PlayerStats>,
    inv: Res<crate::inv_ui::InventoryState>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut ui_pointer: ResMut<UiPointerState>,
    mut kb_focus: Option<ResMut<crate::ui_kit::UiKeyboardFocus>>,
    mut shop: ResMut<ShopState>,
    windows: Res<MovedWindows>,
    layout: Res<UiLayoutMetrics>,
    mut q: ShopConfirmQueries,
) {
    use crate::shop_layout::{ConfirmBtn, CONFIRM_CANT_BUY_RGB, CONFIRM_H, CONFIRM_PRICE_RGB, CONFIRM_W, SHOP_H, SHOP_W};
    use crate::ui_kit::{InputOutcome, KeyboardFocusOwner};
    const SHOP_CONFIRM_FOCUS: KeyboardFocusOwner = KeyboardFocusOwner::Custom("shop_confirm");
    if !f.in_game {
        if let Some(focus) = &mut kb_focus {
            focus.release(SHOP_CONFIRM_FOCUS);
        }
        return;
    }
    let is_open = shop.open && shop.confirm.is_some();
    let shop_at = windows.place(MovableWindow::Shop, &layout);
    for mut node in &mut q.overlay_q {
        node.display = if is_open { Display::Flex } else { Display::None };
        // In the middle of the shop.
        let inset = Vec2::new(SHOP_W - CONFIRM_W, SHOP_H - CONFIRM_H) / 2.0 * crate::bag_layout::SCALE;
        node.left = Val::Px(shop_at.x + inset.x);
        node.top = Val::Px(shop_at.y + inset.y);
    }
    if !is_open || ui_pointer.active_modal != Some(UiSurfaceKind::ShopConfirm) {
        if let Some(focus) = &mut kb_focus {
            focus.release(SHOP_CONFIRM_FOCUS);
        }
        return;
    }
    if let Some(focus) = &mut kb_focus {
        focus.claim(SHOP_CONFIRM_FOCUS);
    }

    let left_held = mouse.pressed(MouseButton::Left);
    let left_released = mouse.just_released(MouseButton::Left);
    let cursor = ui_pointer.cursor_phys;

    let mut action_ok = false;
    let mut action_cancel = false;
    if keys.just_pressed(KeyCode::Escape) {
        return; // Central Escape handler closes only this popup.
    } else if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        action_ok = true;
    }

    let confirmable = shop.confirm.as_ref().is_some_and(|c| c.command(&inv, shop.sell_quantity_supported).is_some());
    let stackable = shop.confirm.as_ref().is_some_and(|c| c.stackable);
    let mut qty_delta: i32 = 0;

    for (art, cn, tf, mut img, mut node) in &mut q.btn_q {
        let hidden = !stackable && matches!(art.btn, ConfirmBtn::Inc | ConfirmBtn::Dec);
        node.display = if hidden { Display::None } else { Display::Flex };
        if hidden {
            continue;
        }
        let enabled = art.btn != ConfirmBtn::Ok || confirmable;
        img.color = if enabled { Color::WHITE } else { Color::srgb(0.45, 0.45, 0.45) };
        let hot = enabled && hit_test_opt(cursor, cn, tf);
        let frame_idx = if hot && left_held {
            1
        } else if hot && art.frames.len() > 2 {
            2
        } else {
            0
        };
        if let Some(h) = art.frames.get(frame_idx).or_else(|| art.frames.first()) {
            img.image = h.clone();
        }
        if hot && left_released && ui_pointer.allows_left(UiSurfaceKind::ShopConfirm) {
            ui_pointer.consume_left();
            match art.btn {
                ConfirmBtn::Inc => qty_delta += 1,
                ConfirmBtn::Dec => qty_delta -= 1,
                ConfirmBtn::Ok => action_ok = true,
                ConfirmBtn::Cancel => action_cancel = true,
            }
        }
    }

    if action_cancel {
        shop.confirm = None;
        if let Some(focus) = &mut kb_focus {
            focus.release(SHOP_CONFIRM_FOCUS);
        }
        audio.play_ui(UiSound::WndOpenClose);
        return;
    }

    if let Some(cfg) = shop.confirm.as_mut() {
        if cfg.stackable {
            // Dùng chung `ui_kit::NumberField` cho phím số/Backspace/mũi tên.
            if cfg.apply_keycodes(&keys) == InputOutcome::Submit {
                action_ok = true;
            }
            if qty_delta != 0 {
                cfg.step_qty(qty_delta);
                audio.play_ui(UiSound::PickPutItem);
            }
        } else if !matches!(cfg.action, ShopConfirmAction::Sell(_)) {
            cfg.qty = 1;
            cfg.input = "1".to_string();
        }
    }

    if action_ok {
        if let Some(command) = shop.confirm.as_ref().and_then(|c| c.command(&inv, shop.sell_quantity_supported)) {
            let _ = net.tx.send(command);
            shop.confirm = None;
            if let Some(focus) = &mut kb_focus {
                focus.release(SHOP_CONFIRM_FOCUS);
            }
            audio.play_ui(UiSound::PickPutItem);
            return;
        }
    }

    if let Some(cfg) = shop.confirm.as_ref() {
        let quantity_valid = cfg.selected_qty().is_some();
        let range_hint = format!("Số lượng: 1–{}", cfg.max_qty);
        let hint = if !quantity_valid { range_hint.as_str() }
            else if cfg.command(&inv, shop.sell_quantity_supported).is_some() { "" }
            else if matches!(cfg.action, ShopConfirmAction::Sell(_)) && cfg.qty != cfg.max_qty && !shop.sell_quantity_supported {
                "Chưa hỗ trợ bán lẻ"
            } else { "Vật phẩm đã thay đổi" };
        for mut text in &mut q.hint_q { if text.text != hint { text.text = hint.into(); } }
        let total = cfg.total();
        let can_afford = matches!(cfg.action, ShopConfirmAction::Sell(_)) || (stats.cash as i64) >= total;
        for (heading, mut image) in &mut q.heading_q {
            let next = match cfg.action {
                ShopConfirmAction::Buy(_) => &heading.buy,
                ShopConfirmAction::Sell(_) => heading.sell.as_ref().unwrap_or(&heading.buy),
                ShopConfirmAction::Repair(_) => heading.repair.as_ref().unwrap_or(&heading.buy),
            };
            if image.image != *next { image.image = next.clone(); }
        }
        let qty_str = if cfg.input.is_empty() { "1".to_string() } else { cfg.input.clone() };
        let price_color = rgb_u8(if can_afford {
            CONFIRM_PRICE_RGB
        } else {
            CONFIRM_CANT_BUY_RGB
        });
        for mut t in &mut q.name_q {
            if t.text != cfg.name {
                t.text = cfg.name.clone();
            }
        }
        for mut t in &mut q.qty_q {
            if t.text != qty_str {
                t.text = qty_str.clone();
            }
        }
        for mut t in &mut q.price_q {
            let s = if quantity_valid { total.to_string() } else { "—".into() };
            if t.text != s {
                t.text = s;
            }
            if t.color != price_color {
                t.color = price_color;
            }
        }
    }
}

