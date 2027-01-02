//! Equipment catalog, ground loot drops, and player equipment/bag items.


/// Exact match to `jx_linux_y::KInventory::AddMoney` (`0x08203a70`):
/// rejects `i32` overflow/underflow or negative totals instead of saturating.
pub fn checked_add_cash(cur: i32, delta: i32) -> Option<i32> {
    cur.checked_add(delta).filter(|&v| v >= 0)
}

pub const EQUIP_SLOT_COUNT: usize = 11;
/// Authentic VLTK 1 `EQUIPMENT_ROOM_WIDTH` × `EQUIPMENT_ROOM_HEIGHT` (6×10 = 60 cells per tab).
pub const BAG_GRID_W: usize = 6;
pub const BAG_GRID_H: usize = 10;
pub const BAG_TABS: u8 = 5;
#[allow(dead_code)]
pub const BAG_CAPACITY: usize = BAG_GRID_W * BAG_GRID_H;
/// Authentic VLTK 1 `REPOSITORY_ROOM_WIDTH` × `REPOSITORY_ROOM_HEIGHT` (6×10 = 60 cells per tab).
pub const STORE_BOX_GRID_W: usize = 6;
pub const STORE_BOX_GRID_H: usize = 10;
pub const STORE_BOX_TABS: u8 = 3;
pub const ITEM_GENRE_EQUIP: u8 = 0;
pub const ITEM_GENRE_MEDICINE: u8 = 1;
pub const ITEM_GENRE_QUEST: u8 = 4;
pub const ITEM_GENRE_TOWNPORTAL: u8 = 5;
pub const ITEM_GENRE_MAGIC: u8 = 6;
/// Conversion rate from Kỳ Trân Các coin (`铜钱`) to silver (`lượng`). Set to 1 for early testing.
pub const KTC_COIN_TO_SILVER: i32 = 1;
/// Authentic sprite path for Thần Hành Phù (`6, 1, 1266`).
pub const SHENXINGFU_ICON: &str = r"\spr\item\special\obj_townportal_l.spr";

/// Returns `true` for virtual Dã Tẩu map-scroll items that are consumed immediately on pickup/grant
/// to increment task counters (`1025` / `1027`) and must never occupy a bag slot in F4:
/// - `(6, 1, 206)`: Thần bí đồ chí (`tasklink_goods.lua`)
/// - `(6, 1, 213)`: Thần Bí Lộ Chí / Mật chí (`tasklink_goods_secret.lua`)
pub fn is_virtual_map_scroll(genre: u8, detail: u16, particular: u16) -> bool {
    genre == ITEM_GENRE_MAGIC && detail == 1 && matches!(particular, 206 | 213)
}

/// Returns the server Lua pickup script for virtual map-scroll items (`206`, `213`).
pub fn virtual_map_scroll_script(genre: u8, detail: u16, particular: u16) -> Option<&'static str> {
    if genre != ITEM_GENRE_MAGIC || detail != 1 {
        return None;
    }
    match particular {
        206 => Some(r"\script\item\tasklink_goods.lua"),
        213 => Some(r"\script\item\tasklink_goods_secret.lua"),
        _ => None,
    }
}

pub const POTION_MAX_STACK: u16 = 99;
/// Mirrors `#define BUY_SELL_SCALE 4` (`KBuySell.h:4`): NPCs buy items back at 25% of base price (min 1).
pub const BUY_SELL_SCALE: i32 = 4;
/// Verified `jx_linux_y::KObj::SetItemBelong` (`0x080bbb50`): 600 frames (~33.3s at 18 FPS).
pub const OBJ_BELONG_TIME_TICKS: u64 = 600;
/// Fallback `ObjData.txt` `LifeTime` for equipment/money objects (2400 frames ≈ 133.3s at 18 FPS).
pub const DEFAULT_GROUND_LIFE_TICKS: u64 = 2400;

/// Authentic fallback `(width, height)` in grid cells from VLTK 1 `settings/item/*.txt` (`宽度`, `高度`).
pub fn default_item_dims(genre: u8, detail: u16, particular: u16) -> (u8, u8) {
    if genre != ITEM_GENRE_EQUIP {
        return (1, 1);
    }
    match detail {
        0 => match particular {
            0 | 1 => (1, 3), // Kiếm, Đao
            2 | 3 => (1, 4), // Côn, Thương
            4 | 5 => (2, 3), // Chùy, Song Đao
            _ => (1, 3),
        },
        1 => match particular {
            2 => (2, 2), // Tụ Tiễn (Nỏ)
            _ => (1, 1), // Phi Tiêu, Phi Đao
        },
        2 => (2, 3),  // Áo
        3 => (1, 1),  // Nhẫn
        4 => (2, 1),  // Dây chuyền
        5 => (2, 2),  // Giày
        6 => (2, 1),  // Đai lưng
        7 => (2, 2),  // Mũ
        8 => (1, 2),  // Bao tay
        9 => (1, 2),  // Ngọc bội
        10 => (2, 3), // Ngựa
        _ => (1, 1),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PotionEffect {
    pub attr_id: u16, // 153 = life_potion_v, 154 = mana_potion_v, 95 = stamina_replenish_v, 109 = antidote
    pub rate: i32,    // restored per GAME_UPDATE_TIME (10 frames)
    pub frames: i32,  // total duration in frames (18 FPS)
}

#[derive(Clone, Debug)]
pub struct PotionTemplate {
    pub name: String,
    pub detail: u8, // 0=HP, 1=MP, 2=Yellow (HP+MP), 3=Stamina, 4=Antidote
    pub level: i32, // 1..=5
    pub price: i32,
    pub icon: String,
    pub obj_idx: i32,
    #[allow(dead_code)]
    pub desc: String,
    pub effects: Vec<PotionEffect>,
}

/// Exact VLTK (`KItemList::ms_ActivedEquip`) activator pairs for each equipment slot.
pub const ACTIVATED_BY: [[usize; 2]; EQUIP_SLOT_COUNT] = [
    [3, 1], // 0 Mũ         <- Áo, Dây chuyền
    [4, 7], // 1 Dây chuyền <- Đai lưng, Nhẫn 2
    [1, 3], // 2 Vũ khí     <- Dây chuyền, Áo
    [7, 4], // 3 Áo         <- Nhẫn 2, Đai lưng
    [8, 5], // 4 Đai lưng   <- Ngọc bội, Bao tay
    [9, 6], // 5 Bao tay    <- Giày, Nhẫn 1
    [2, 0], // 6 Nhẫn 1     <- Vũ khí, Mũ
    [5, 8], // 7 Nhẫn 2     <- Bao tay, Ngọc bội
    [9, 6], // 8 Ngọc bội   <- Giày, Nhẫn 1
    [2, 0], // 9 Giày       <- Vũ khí, Mũ
    [10, 10], // 10 Ngựa    <- `ms_ActivedEquip[10]` (`0x082b1080`); `GetEquipEnhance` (`0x08078f20`) trả 3 trực tiếp
];

/// Five-elements mutual generation (`KMath.cpp`: Kim 0 -> Thủy 2 -> Mộc 1 -> Hỏa 3 -> Thổ 4 -> Kim 0).
pub fn accrues(src: u8, dst: u8) -> bool {
    matches!((src, dst), (0, 2) | (2, 1) | (1, 3) | (3, 4) | (4, 0))
}

/// Which source element generates `dst`.
#[allow(dead_code)]
pub fn accrued_by(dst: u8) -> u8 {
    match dst {
        0 => 4,
        1 => 2,
        2 => 0,
        3 => 1,
        4 => 3,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagicLine {
    pub attr_id: u16,
    pub val: i32,
    pub param3: i32,
}

pub fn equip_slots_for_detail(detail: u16) -> &'static [usize] {
    match detail {
        0 | 1 => &[2],    // melee / range weapon -> Vũ khí
        2 => &[3],        // armor -> Áo
        3 => &[6, 7],     // ring -> Nhẫn 1 / Nhẫn 2
        4 => &[1],        // amulet -> Dây chuyền
        5 => &[9],        // boot -> Giày
        6 => &[4],        // belt -> Đai lưng
        7 => &[0],        // helm -> Mũ
        8 => &[5],        // cuff -> Bao tay
        9 => &[8],        // pendant -> Ngọc bội
        10 => &[10],      // horse -> Ngựa
        _ => &[],
    }
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct ItemTemplate {
    pub name: String,
    pub detail: u8,
    pub particular: u8,
    pub level: i32,
    pub req_level: i32,
    /// `magic_requiresex` (38): `None` = unisex, `Some(0)` = Male, `Some(1)` = Female.
    pub req_sex: Option<u8>,
    /// `magic_requirestr` (32)
    pub req_str: i32,
    /// `magic_requiredex` (33)
    pub req_dex: i32,
    /// `magic_requirevit` (34)
    pub req_vit: i32,
    /// `magic_requireeng` (35)
    pub req_eng: i32,
    /// `magic_requireseries` (37): `Some(0..=4)` (0 = Kim is valid).
    pub req_series: Option<u8>,
    /// `magic_requiremenpai` (39): `Some(0..=9)` (0 = Thiếu Lâm is valid).
    pub req_faction: Option<u8>,
    pub price: i32,
    pub icon: String,
    pub obj_idx: i32,
    pub min_dmg: i32,
    pub max_dmg: i32,
    pub defense: i32,
    pub attack_rating_pct: i32,
    pub min_dmg_range: (i32, i32),
    pub max_dmg_range: (i32, i32),
    pub defense_range: (i32, i32),
    pub max_durability_range: (i32, i32),
    pub attack_rating_pct_range: (i32, i32),
    /// Extra SHXT base attributes (e.g. horse `85, 88, 93, 111, 114, 150`) as `(attr_id, min, max)`.
    pub base_attribs: Vec<(u16, i32, i32)>,
    /// `Durability` column in `settings/item/*.txt` (`0` for rings/amulets/pendants/horses that don't wear).
    pub max_durability: i32,
    /// Grid footprint (`宽度` × `高度`) in 6×10 Bag & StoreBox.
    pub width: u8,
    pub height: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemInstance {
    pub uid: u32,
    pub name: String,
    pub genre: u8,
    pub count: u16,
    pub detail: u16,
    pub particular: u16,
    pub series: u8, // 0 Kim, 1 Mộc, 2 Thủy, 3 Hỏa, 4 Thổ
    pub level: i32,
    pub req_level: i32,
    /// `magic_requiresex` (38): `None` = unisex, `Some(0)` = Male, `Some(1)` = Female.
    pub req_sex: Option<u8>,
    /// `magic_requirestr` (32)
    pub req_str: i32,
    /// `magic_requiredex` (33)
    pub req_dex: i32,
    /// `magic_requirevit` (34)
    pub req_vit: i32,
    /// `magic_requireeng` (35)
    pub req_eng: i32,
    /// `magic_requireseries` (37): `Some(0..=4)` (0 = Kim is valid).
    pub req_series: Option<u8>,
    /// `magic_requiremenpai` (39): `Some(0..=9)` for sect-restricted Hoàng Kim gear.
    pub req_faction: Option<u8>,
    pub quality: u8, // 0 = normal (white), 1 = magic (blue), 2 = gold (Hoàng Kim), 3 = purple (enchasable)
    pub price: i32,
    pub icon: String,
    pub obj_idx: i32,
    pub min_dmg: i32,
    pub max_dmg: i32,
    pub defense: i32,
    /// `magic_attackratingenhance_p` (167) base weapon accuracy % modifier.
    pub attack_rating_pct: i32,
    /// Current durability (`-1` = indestructible / non-wearing; `0` = broken when `max_durability > 0`).
    pub durability: i32,
    /// Maximum durability from `settings/item/*.txt` (`0` = no durability system on this slot).
    pub max_durability: i32,
    /// Grid footprint (`1..=6` × `1..=10`) from `settings/item/*.txt` (`宽度` × `高度`).
    pub width: u8,
    pub height: u8,
    /// Top-left cell coordinate in 6×10 Bag or StoreBox (`u8::MAX` if unassigned / worn).
    pub grid_x: u8,
    pub grid_y: u8,
    /// Tab index within Bag (`0..BAG_TABS`) or StoreBox (`0..STORE_BOX_TABS`).
    pub grid_tab: u8,
    /// 1-based `004/goldequip.txt` ID (`0` for non-table items).
    pub gold_id: u16,
    /// `nGeneratorLevel[0..6]` of a purple item: `0` = no slot, `-1` = empty slot, otherwise the
    /// 1-based row of `004/magicattriblevel.txt`. Slots fill in order, so `magic[i]` is slot `i`.
    /// An ore with an attribute keeps the attribute ID in the first entry.
    pub ma_levels: [i16; 6],
    /// `所在套装` set ID from `004/goldequip.txt` (`0` if not part of a set).
    pub gold_set_id: u16,
    /// Total distinct pieces in `gold_set_id` required to unlock all hidden attributes on the set.
    pub gold_set_total: u8,
    /// Sum of rolled `nGeneratorLevel` across the item's magic attributes (`GetTotalMagicLevel`).
    pub magic_level_sum: i32,
    /// Original template price (`KItem::GetPrice`) for authentic `GetRepairPrice` calculation.
    pub base_price: i32,
    /// Up to 6 magic attributes: even indices (0, 2, 4) = dòng hiện, odd indices (1, 3, 5) = dòng ẩn.
    pub magic: Vec<MagicLine>,
    /// Parallel frame durations for medicine attributes; empty for equipment.
    pub magic_times: Vec<i32>,
    /// `m_forbitProp.bForbitSell` from `settings/forbititem.ini`. `true` blocks NPC sell.
    pub forbit_sell: bool,
    /// Stacking rule from `*_stack.txt` (`KItemList::StackItem` `0x0807ba40`).
    pub stack: StackRule,
}

/// Stacking rule for one item template (`KItemList::StackItem` `0x0807ba40`,
/// `KItem::IsSameForStackWith` `0x08070230`, `KBPT_*::SetItemStackProp` `0x081f9cc0`/`0x081f9d40`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StackRule {
    pub max_stack: u16,
    pub cmp_level: bool,
    pub cmp_series: bool,
    pub cmp_magic_levels: [bool; 6],
}

impl StackRule {
    pub const NONE: Self = Self {
        max_stack: 0,
        cmp_level: false,
        cmp_series: false,
        cmp_magic_levels: [false; 6],
    };

    pub const fn fixed(max_stack: u16) -> Self {
        Self {
            max_stack,
            cmp_level: false,
            cmp_series: false,
            cmp_magic_levels: [false; 6],
        }
    }

    #[inline]
    pub const fn is_stackable(self) -> bool {
        self.max_stack > 1
    }

    #[inline]
    pub const fn limit(self) -> u16 {
        if self.max_stack > 1 {
            self.max_stack
        } else {
            1
        }
    }
}

/// One `[Item_N]` row of `settings/forbititem.ini`, matching `KForbitItemBase::TItemInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForbitItemRule {
    pub genre: i32,
    pub detail: i32,
    pub detail2: i32,
    pub particular: i32,
    pub particular2: i32,
    pub quality: i32,
    pub level: i32,
    pub detail_range: bool,
    pub particular_range: bool,
    pub forbit_sell: bool,
}

/// Map Rust `ItemInstance.quality` to original `nItemQuality`.
/// Rust: 0 trắng, 1 xanh, 2 Hoàng Kim, 3 tím. Gốc: 0 trắng/xanh, 1 Hoàng Kim, 2 tím, 4 Bạch Kim.
pub fn original_item_quality(quality: u8) -> i32 {
    match quality {
        2 => 1,
        3 => 2,
        _ => 0,
    }
}

impl ForbitItemRule {
    /// First matching row wins, same order as `KItemSet::Add` (`0x08082100`).
    pub fn matches(&self, item: &ItemInstance) -> bool {
        if self.genre != -1 && self.genre != i32::from(item.genre) {
            return false;
        }
        if self.level >= 0 && self.level != item.level {
            return false;
        }
        let quality = original_item_quality(item.quality);
        if self.quality != -1 && self.quality != quality {
            return false;
        }
        if quality == 1 || quality == 4 {
            let record = i32::from(item.gold_id);
            return if self.detail_range {
                self.detail <= record && record <= self.detail2
            } else {
                self.detail == -1 || self.detail == record
            };
        }
        let particular_ok = if self.particular_range {
            self.particular <= i32::from(item.particular) && i32::from(item.particular) <= self.particular2
        } else {
            self.particular == -1 || self.particular == i32::from(item.particular)
        };
        if !particular_ok {
            return false;
        }
        if self.detail_range {
            self.detail <= i32::from(item.detail) && i32::from(item.detail) <= self.detail2
        } else {
            self.detail == -1 || self.detail == i32::from(item.detail)
        }
    }
}

impl Default for ItemInstance {
    fn default() -> Self {
        Self {
            uid: 0,
            name: String::new(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 0,
            particular: 0,
            series: 0,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 0,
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
            base_price: 0,
            magic: Vec::new(),
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: StackRule::NONE,
        }
    }
}

/// `[Repair]` parameters loaded from `settings/item/ABradeRate.ini`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairParams {
    pub price_scale: i32,
    pub magic_scale: i32,
}

impl Default for RepairParams {
    fn default() -> Self {
        Self {
            price_scale: 50,
            magic_scale: 16,
        }
    }
}


impl ItemInstance {
    /// Number of enchasing slots of a purple item, filled or empty.
    pub fn enchase_slots(&self) -> usize {
        self.ma_levels.iter().take_while(|&&lv| lv != 0).count()
    }

    /// Mirrors `KItem::m_CommonAttrib.bStack` (`0x0807ba40`).
    /// Keeps SHXT ores (`is_ore()`, `是否叠放 = 0` in `magicscript.txt`) non-stackable
    /// because each stone is placed individually in enchase slots.
    pub fn is_stackable(&self) -> bool {
        self.stack.is_stackable() && !self.is_ore()
    }

    /// Mirrors `KItem::m_nMaxDurability` for stackable items (`0x0807ba40`), `1` when non-stackable.
    pub fn max_stack(&self) -> u16 {
        if self.is_stackable() {
            self.stack.limit()
        } else {
            1
        }
    }

    /// Mirrors `KItem::CanBeRepaired()` in `jx_linux_y` (`0x0806e9e0`):
    /// only equipment (`genre == 0`), excluding masks (`detail == 11`), with finite durability
    /// below `max_durability`.
    pub fn can_be_repaired(&self) -> bool {
        self.genre == ITEM_GENRE_EQUIP
            && self.detail != 11
            && self.durability != -1
            && self.max_durability > 0
            && self.durability < self.max_durability
    }

    /// Mirrors `KItem::GetRepairPrice()` in `jx_linux_y` (`0x0806f0a0`) with exact integer division order:
    /// `(((price * price_scale) / 100) * (max_dur - cur_dur) / max_dur) * (magic_scale + magic_level_sum) / magic_scale`.
    pub fn repair_price(&self, params: RepairParams) -> i32 {
        if params.magic_scale == 0 || !self.can_be_repaired() {
            return 0;
        }
        let price = if self.base_price > 0 {
            self.base_price
        } else {
            self.price
        } as i64;
        let base_part = (price * params.price_scale as i64) / 100;
        let missing = (self.max_durability - self.durability) as i64;
        let dur_part = (base_part * missing) / self.max_durability as i64;
        let scale_sum = (params.magic_scale + self.magic_level_sum) as i64;
        ((dur_part * scale_sum) / params.magic_scale as i64).max(0) as i32
    }

    /// Mirrors `KBuySell::Sell` (`0x081fbd50`): genre 4 and `bForbitSell` cannot be sold.
    /// Original sell does not inspect `nItemQuality`.
    pub fn is_sellable(&self) -> bool {
        self.genre != ITEM_GENRE_QUEST && !self.forbit_sell
    }

    /// Mirrors `KBuySell::Sell` (`0x081fbd50`): `KItem::GetPrice` (`price * count`) / 4, no min 1.
    pub fn sell_price(&self) -> i32 {
        self.sell_price_for_qty(self.count)
    }

    /// Compute sell price for `qty` units using the same rounding rule as `KBuySell::Sell` (`#353`, `#475`).
    pub fn sell_price_for_qty(&self, qty: u16) -> i32 {
        if !self.is_sellable() {
            return 0;
        }
        self.price.max(0).saturating_mul(qty.max(1) as i32) / BUY_SELL_SCALE
    }

    /// Mirrors `KItemList::StackItem` (`0x0807ba40`) + `KItem::IsSameForStackWith` (`0x08070230`).
    pub fn can_stack_with(&self, other: &ItemInstance) -> bool {
        self.is_stackable()
            && other.is_stackable()
            && self.max_stack() == other.max_stack()
            && self.genre == other.genre
            && self.detail == other.detail
            && self.particular == other.particular
            && (!self.stack.cmp_level || self.level == other.level)
            && (!self.stack.cmp_series || self.series == other.series)
            && (0..6).all(|i| !self.stack.cmp_magic_levels[i] || self.ma_levels[i] == other.ma_levels[i])
    }

    /// Huyền Tinh and the ores of the enchasing system. `magicscript.txt` gives them no stacks
    /// (`是否叠放` = 0), because every stone has its own element and attribute.
    pub fn is_ore(&self) -> bool {
        self.genre == ITEM_GENRE_MAGIC && self.detail == 1 && matches!(self.particular, 147 | 149..=154 | 200..=205)
    }

    pub fn is_indestructible(&self) -> bool {
        self.magic.iter().any(|m| m.attr_id == 43) || (self.max_durability > 0 && self.durability < 0)
    }

    pub fn is_broken(&self) -> bool {
        self.genre == ITEM_GENRE_EQUIP && self.max_durability > 0 && self.durability == 0
    }

    pub fn dims(&self) -> (usize, usize) {
        (self.width.max(1) as usize, self.height.max(1) as usize)
    }

    pub fn protocol_fields(&self, active_count: u8) -> String {
        let magic_csv = if self.magic.is_empty() {
            "none".to_string()
        } else if self.genre == ITEM_GENRE_MEDICINE && self.magic_times.len() == self.magic.len() {
            self.magic
                .iter()
                .zip(self.magic_times.iter())
                .map(|(m, &t)| format!("{}:{}:{}", m.attr_id, m.val, t))
                .collect::<Vec<_>>()
                .join(",")
        } else {
            self.magic
                .iter()
                .map(|m| {
                    if m.param3 != 0 {
                        format!("{}:{}:{}", m.attr_id, m.val, m.param3)
                    } else {
                        format!("{}:{}", m.attr_id, m.val)
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let icon = if self.icon.is_empty() {
            "none".to_string()
        } else {
            self.icon.replace(' ', "_")
        };
        let name = self.name.replace(' ', "_");
        let req_sex = self.req_sex.map(|s| s as i32).unwrap_or(-1);
        let req_faction = self.req_faction.map(|f| f as i32).unwrap_or(-1);
        let w = self.width.max(1);
        let h = self.height.max(1);
        format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} g{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{} {}",
            self.uid,
            self.detail,
            self.particular,
            self.series,
            self.level,
            self.req_level,
            req_sex,
            self.quality,
            active_count,
            self.min_dmg,
            self.max_dmg,
            self.defense,
            self.price,
            magic_csv,
            icon,
            self.genre,
            self.count,
            self.durability,
            self.max_durability,
            w,
            h,
            self.grid_x,
            self.grid_y,
            self.grid_tab,
            self.req_str,
            self.req_dex,
            req_faction,
            self.attack_rating_pct,
            self.gold_set_id,
            self.gold_set_total,
            self.magic_level_sum,
            self.base_price,
            self.gold_id,
            self.enchase_slots(),
            i32::from(self.forbit_sell),
            self.max_stack(),
            name
        )
    }
}

/// Check whether an item of size `(w, h)` can be placed at `(gx, gy)` inside tab `tab` of a `grid_w × grid_h` room
/// without going out of bounds or overlapping any existing item in that tab (optionally ignoring `ignore_uid`).
pub fn grid_can_place(
    items: &[ItemInstance],
    tab: u8,
    grid_w: usize,
    grid_h: usize,
    gx: usize,
    gy: usize,
    w: usize,
    h: usize,
    ignore_uid: Option<u32>,
) -> bool {
    if w == 0 || h == 0 || gx + w > grid_w || gy + h > grid_h {
        return false;
    }
    for it in items {
        if it.grid_tab != tab || ignore_uid == Some(it.uid) {
            continue;
        }
        if it.grid_x == u8::MAX || it.grid_y == u8::MAX {
            continue;
        }
        let ix = it.grid_x as usize;
        let iy = it.grid_y as usize;
        let (iw, ih) = it.dims();
        let overlap_x = gx < ix + iw && ix < gx + w;
        let overlap_y = gy < iy + ih && iy < gy + h;
        if overlap_x && overlap_y {
            return false;
        }
    }
    true
}

/// Find the first top-left `(x, y)` in a single tab `tab` (scanning row-by-row, left-to-right,
/// matching `KItemRoom::FindRoom`) that fits an item of size `(w, h)` in `grid_w × grid_h`.
pub fn grid_find_first_fit_in_tab(
    items: &[ItemInstance],
    tab: u8,
    grid_w: usize,
    grid_h: usize,
    w: usize,
    h: usize,
    ignore_uid: Option<u32>,
) -> Option<(u8, u8)> {
    if w == 0 || h == 0 || w > grid_w || h > grid_h {
        return None;
    }
    for gy in 0..=(grid_h - h) {
        for gx in 0..=(grid_w - w) {
            if grid_can_place(items, tab, grid_w, grid_h, gx, gy, w, h, ignore_uid) {
                return Some((gx as u8, gy as u8));
            }
        }
    }
    None
}

/// Find the first fit `(tab, gx, gy)` across `0..num_tabs`, trying `pref_tab` first if provided.
#[allow(clippy::too_many_arguments)]
pub fn grid_find_first_fit(
    items: &[ItemInstance],
    num_tabs: u8,
    pref_tab: Option<u8>,
    grid_w: usize,
    grid_h: usize,
    w: usize,
    h: usize,
    ignore_uid: Option<u32>,
) -> Option<(u8, u8, u8)> {
    if let Some(pt) = pref_tab.filter(|&t| t < num_tabs) {
        if let Some((gx, gy)) = grid_find_first_fit_in_tab(items, pt, grid_w, grid_h, w, h, ignore_uid) {
            return Some((pt, gx, gy));
        }
    }
    for tab in 0..num_tabs {
        if pref_tab == Some(tab) {
            continue;
        }
        if let Some((gx, gy)) = grid_find_first_fit_in_tab(items, tab, grid_w, grid_h, w, h, ignore_uid) {
            return Some((tab, gx, gy));
        }
    }
    None
}

/// `KItemList::ExchangeItem`: an item put on exactly one other item takes its place. The original
/// then holds the other item on the hand; here it goes to the old place of the first item, or to
/// the first free place of that room, so that it is always in a room.
///
/// `target` is `None` when both places are in the same room. Returns the other item and its new place.
pub fn plan_exchange(
    source: &[ItemInstance],
    source_tabs: u8,
    target: Option<&[ItemInstance]>,
    uid: u32,
    (tab, gx, gy): (u8, u8, u8),
    grid_w: usize,
    grid_h: usize,
) -> Option<(u32, (u8, u8, u8))> {
    let held = source.iter().find(|i| i.uid == uid)?;
    let (w, h) = held.dims();
    let (x, y) = (gx as usize, gy as usize);
    if x + w > grid_w || y + h > grid_h {
        return None;
    }
    let mut in_the_way = target.unwrap_or(source).iter().filter(|i| {
        i.uid != uid && !grid_can_place(std::slice::from_ref(*i), tab, grid_w, grid_h, x, y, w, h, None)
    });
    let other = in_the_way.next()?;
    if in_the_way.next().is_some() {
        return None;
    }
    let mut after: Vec<ItemInstance> = source.iter().filter(|i| i.uid != uid && i.uid != other.uid).cloned().collect();
    if target.is_none() {
        after.push(ItemInstance { grid_tab: tab, grid_x: gx, grid_y: gy, ..held.clone() });
    }
    let (ow, oh) = other.dims();
    let old = (held.grid_tab, held.grid_x, held.grid_y);
    let fits_old = grid_can_place(&after, old.0, grid_w, grid_h, old.1 as usize, old.2 as usize, ow, oh, None);
    let place = if fits_old {
        old
    } else {
        grid_find_first_fit(&after, source_tabs, Some(old.0), grid_w, grid_h, ow, oh, None)?
    };
    Some((other.uid, place))
}

/// Ensure every item in `items` has a valid non-overlapping `(grid_tab, grid_x, grid_y)` inside `num_tabs` × `grid_w × grid_h`.
/// Preserves existing valid coordinates and assigns first-fit slots for legacy/unplaced items.
pub fn grid_ensure_all_placed(items: &mut [ItemInstance], num_tabs: u8, grid_w: usize, grid_h: usize) {
    let tabs = (num_tabs.max(1)) as usize;
    let mut occ = vec![vec![false; grid_w * grid_h]; tabs];
    let mut need_place = Vec::new();
    for (idx, it) in items.iter_mut().enumerate() {
        let (w, h) = it.dims();
        let tab = (it.grid_tab as usize).min(tabs - 1);
        it.grid_tab = tab as u8;
        let gx = it.grid_x as usize;
        let gy = it.grid_y as usize;
        let mut ok = it.grid_x != u8::MAX && it.grid_y != u8::MAX && gx + w <= grid_w && gy + h <= grid_h;
        if ok {
            'chk: for dy in 0..h {
                for dx in 0..w {
                    if occ[tab][(gy + dy) * grid_w + (gx + dx)] {
                        ok = false;
                        break 'chk;
                    }
                }
            }
        }
        if ok {
            for dy in 0..h {
                for dx in 0..w {
                    occ[tab][(gy + dy) * grid_w + (gx + dx)] = true;
                }
            }
        } else {
            it.grid_x = u8::MAX;
            it.grid_y = u8::MAX;
            need_place.push(idx);
        }
    }
    for idx in need_place {
        let (w, h) = items[idx].dims();
        let pref = (items[idx].grid_tab as usize).min(tabs - 1);
        let mut placed = false;
        let tab_order = std::iter::once(pref).chain((0..tabs).filter(|&t| t != pref));
        'search: for t in tab_order {
            for gy in 0..=grid_h.saturating_sub(h) {
                for gx in 0..=grid_w.saturating_sub(w) {
                    let mut fits = true;
                    'chk2: for dy in 0..h {
                        for dx in 0..w {
                            if occ[t][(gy + dy) * grid_w + (gx + dx)] {
                                fits = false;
                                break 'chk2;
                            }
                        }
                    }
                    if fits {
                        for dy in 0..h {
                            for dx in 0..w {
                                occ[t][(gy + dy) * grid_w + (gx + dx)] = true;
                            }
                        }
                        items[idx].grid_tab = t as u8;
                        items[idx].grid_x = gx as u8;
                        items[idx].grid_y = gy as u8;
                        placed = true;
                        break 'search;
                    }
                }
            }
        }
        if !placed {
            items[idx].grid_tab = 0;
            items[idx].grid_x = 0;
            items[idx].grid_y = 0;
        }
    }
}

/// Count how many 1×1 cells are still free across `num_tabs` tabs of `grid_w × grid_h`.
pub fn grid_free_cells(items: &[ItemInstance], num_tabs: u8, grid_w: usize, grid_h: usize) -> usize {
    let tabs = (num_tabs.max(1)) as usize;
    let mut occ = vec![vec![false; grid_w * grid_h]; tabs];
    for it in items {
        if it.grid_x == u8::MAX || it.grid_y == u8::MAX {
            continue;
        }
        let tab = (it.grid_tab as usize).min(tabs - 1);
        let gx = it.grid_x as usize;
        let gy = it.grid_y as usize;
        let (w, h) = it.dims();
        for dy in 0..h {
            for dx in 0..w {
                if gx + dx < grid_w && gy + dy < grid_h {
                    occ[tab][(gy + dy) * grid_w + (gx + dx)] = true;
                }
            }
        }
    }
    occ.into_iter().flatten().filter(|&used| !used).count()
}

#[derive(Clone, Debug)]
pub enum GroundKind {
    Money(i32),
    Item(ItemInstance),
}

#[derive(Clone, Debug)]
pub struct GroundItem {
    pub id: u32,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub spawned_tick: u64,
    /// Account name that owns this drop during the protection window (`m_nBelong`).
    pub owner: Option<String>,
    /// Tick when ownership protection expires (`spawned_tick + OBJ_BELONG_TIME_TICKS`).
    pub belong_until: u64,
    /// Lifetime in ticks from `ObjData.txt` `LifeTime` (fallback `DEFAULT_GROUND_LIFE_TICKS`).
    pub life_ticks: u64,
    pub kind: GroundKind,
}

impl GroundItem {
    pub fn obj_idx(&self) -> i32 {
        match &self.kind {
            GroundKind::Money(amt) => {
                if *amt <= 200 {
                    267
                } else if *amt <= 1000 {
                    268
                } else if *amt <= 5000 {
                    269
                } else if *amt <= 10000 {
                    270
                } else {
                    271
                }
            }
            GroundKind::Item(item) => item.obj_idx,
        }
    }

    pub fn protocol_line(&self) -> String {
        let obj = self.obj_idx();
        match &self.kind {
            GroundKind::Money(amt) => {
                format!(
                    "drop {} {} {} money {} 0 {} {}_lượng\n",
                    self.id, self.x, self.y, obj, amt, amt
                )
            }
            GroundKind::Item(item) => {
                format!(
                    "drop {} {} {} item {} {} {} {}\n",
                    self.id,
                    self.x,
                    self.y,
                    obj,
                    item.quality,
                    item.level,
                    item.name.replace(' ', "_")
                )
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct MagicAttrRow {
    pub is_prefix: bool,
    pub series_req: Option<u8>,
    pub req_level: i32,
    pub attr_id: u16,
    pub min_val: i32,
    pub max_val: i32,
    pub min_val2: i32,
    pub max_val2: i32,
    pub min_val3: i32,
    pub max_val3: i32,
    pub drop_rates: [i32; 10],
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct SimpleItemTemplate {
    pub name: String,
    pub genre: u8,
    pub detail: u16,
    pub particular: u16,
    pub price: i32,
    pub icon: String,
    pub obj_idx: i32,
    pub width: u8,
    pub height: u8,
    pub desc: String,
    pub stackable: bool,
    pub stack: StackRule,
    pub script: String,
    pub quickbar_allowed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct ShopGoodSpec {
    pub goods_id: usize,
    pub genre: u8,
    pub detail: u16,
    pub particular: u16,
    pub series: u8,
    pub level: i32,
    pub silver_price: i32,
    pub coin_price: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct DropItemParam {
    pub genre: u8,
    pub detail: u16,
    pub particular: u16,
    pub rate: i32,
}

#[derive(Clone, Debug)]
pub struct DropRateTable {
    pub rand_range: i32,
    pub magic_rate: i32,
    pub money_rate: i32,
    pub money_scale: i32,
    pub min_item_level: i32,
    pub max_item_level: i32,
    pub min_item_level_scale: i32,
    pub max_item_level_scale: i32,
    pub items: Vec<DropItemParam>,
}


pub const QUALITY_PURPLE: u8 = 3;

/// One row of `settings/item/004/magicattriblevel.txt`: one level of one enchasable attribute.
#[derive(Clone, Copy, Debug)]
pub struct EnchaseRow {
    pub attr_id: u16,
    /// Visible attributes go in slots 0, 2, 4 and hidden ones in slots 1, 3, 5.
    pub is_prefix: bool,
    pub level: i32,
    pub p1: (i32, i32),
    pub p3: (i32, i32),
    /// `SWORD`..`PENDANT`: the value on each equipment kind, `0` = does not fit.
    pub equip_value: [i64; 19],
    /// `METAL`..`EARTH`: the value in percent on each element, `0` = does not fit.
    pub series_value: [i32; 5],
}

impl EnchaseRow {
    /// `isMagicMatchEquip` + `isMagicMatchSeries` of `equip_enchase.lua`.
    pub fn fits(&self, detail: u16, particular: u16, series: u8) -> bool {
        // `EQUIP_COLUMNS`: first column and number of columns of each `detail`. A `particular`
        // that is out of range uses the first column.
        const COLUMNS: [(usize, usize); 10] =
            [(0, 6), (6, 3), (9, 1), (10, 1), (11, 2), (13, 1), (14, 1), (15, 1), (16, 1), (17, 2)];
        let Some(&(first, count)) = COLUMNS.get(detail as usize) else {
            return false;
        };
        let particular = particular as usize;
        let column = first + if particular < count { particular } else { 0 };
        self.equip_value[column] > 0 && self.series_value.get(series as usize).is_some_and(|&v| v > 0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GoldMagicRow {
    pub attr_id: u16,
    pub p1_min: i32,
    pub p1_max: i32,
    pub p3_min: i32,
    pub p3_max: i32,
}

#[derive(Clone, Debug)]
pub struct GoldEquipTemplate {
    pub gold_id: u16,
    pub name: String,
    pub genre: u8,
    pub detail: u16,
    pub particular: u16,
    pub icon: String,
    pub obj_idx: i32,
    pub width: u8,
    pub height: u8,
    pub series: u8,
    pub price: i32,
    pub level: i32,
    pub min_dmg: i32,
    pub max_dmg: i32,
    pub defense: i32,
    pub max_durability: i32,
    pub attack_rating_pct: i32,
    pub req_level: i32,
    pub req_sex: Option<u8>,
    pub req_str: i32,
    pub req_dex: i32,
    pub req_vit: i32,
    pub req_eng: i32,
    pub req_series: Option<u8>,
    pub req_faction: Option<u8>,
    pub magic_indices: [i32; 6],
    pub set_id: u16,
    pub set_total: u8,
}

#[derive(Clone, Default)]
pub struct ItemCatalog {
    pub templates: Vec<ItemTemplate>,
    pub magic_rows: Vec<MagicAttrRow>,
    /// 1-based rows from `settings/item/004/magicattrib_ge.txt` (index `id - 1`).
    pub gold_magic_rows: Vec<GoldMagicRow>,
    /// `004/magicattriblevel.txt`, indexed by `ma_levels - 1`.
    pub enchase_rows: Vec<EnchaseRow>,
    /// 1-based rows from `settings/item/004/goldequip.txt` (index `gold_id - 1`).
    pub gold_equips: Vec<GoldEquipTemplate>,
    pub potions: Vec<PotionTemplate>,
    pub simple_items: Vec<SimpleItemTemplate>,
    /// 1-based index into `settings/goods.txt` (index 0 is a dummy placeholder).
    pub goods: Vec<ShopGoodSpec>,
    /// 1-based `shop_id` from `settings/buysell.txt` -> list of `goods_id` entries.
    pub shops: std::collections::HashMap<i32, Vec<usize>>,
    /// Normalized virtual path (e.g. `settings/item/npcdroprate.ini`) -> parsed `DropRateTable`.
    pub drop_rates: std::collections::HashMap<String, DropRateTable>,
    /// `world_id` -> normalized `NormalDropRate` virtual path from `settings/MapList.ini`.
    pub map_normal_drop_rates: std::collections::HashMap<i32, String>,
    /// Fallback drop-rate key in `drop_rates` (e.g. `"settings/item/npcdroprate.ini"`).
    pub default_drop_key: String,
    /// `ObjData.txt` row `DataID` -> `LifeTime` in frames (18 FPS).
    pub obj_lifetimes: std::collections::HashMap<i32, u64>,
    /// Rows of `settings/forbititem.ini`, grouped by original genre (`m_arItems[genre]`).
    pub forbit_rules: Vec<ForbitItemRule>,
}

fn normalize_drop_key(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl ItemCatalog {
    pub fn obj_lifetime(&self, obj_idx: i32) -> u64 {
        self.obj_lifetimes
            .get(&obj_idx)
            .copied()
            .filter(|&v| v > 0)
            .unwrap_or(DEFAULT_GROUND_LIFE_TICKS)
    }

    pub fn shop_contains(&self, shop_id: i32, goods_id: usize) -> bool {
        self.shops
            .get(&shop_id)
            .is_some_and(|list| list.contains(&goods_id))
    }

    pub fn good_spec(&self, goods_id: usize) -> Option<&ShopGoodSpec> {
        if goods_id == 0 {
            return None;
        }
        self.goods.get(goods_id)
    }

    pub fn find_equip_template(&self, detail: u16, particular: u16, level: i32) -> Option<&ItemTemplate> {
        let Ok(detail) = u8::try_from(detail) else {
            return None;
        };
        let Ok(particular) = u8::try_from(particular) else {
            return None;
        };
        self.templates
            .iter()
            .find(|t| t.detail == detail && t.particular == particular && t.level == level)
            .or_else(|| {
                self.templates
                    .iter()
                    .find(|t| t.detail == detail && t.particular == particular)
            })
    }

    pub fn find_simple_item(&self, genre: u8, detail: u16, particular: u16) -> Option<&SimpleItemTemplate> {
        if genre == ITEM_GENRE_MAGIC {
            return self
                .simple_items
                .iter()
                .find(|s| s.genre == genre && s.detail == detail && s.particular == particular);
        }
        if genre == ITEM_GENRE_QUEST {
            return self
                .simple_items
                .iter()
                .find(|s| s.genre == genre && s.detail == detail);
        }
        self.simple_items
            .iter()
            .find(|s| s.genre == genre && s.detail == detail)
            .or_else(|| self.simple_items.iter().find(|s| s.genre == genre))
    }

    /// Returns the Lua script path (e.g. `\script\item\collectmeat.lua`) for a magicscript/simple item.
    pub fn item_script(&self, genre: u8, detail: u16, particular: u16) -> Option<&str> {
        self.find_simple_item(genre, detail, particular)
            .map(|s| s.script.as_str())
            .filter(|s| !s.is_empty() && (s.starts_with('\\') || s.starts_with('/')))
    }

    /// Validates whether `(genre, detail, particular, level)` may be placed in the 1–9 quickbar,
    /// mirroring `KItemList::_CheckIsImmediaItemSkill` (`0x08075cb0`), and returns its display name.
    pub fn validate_quickbar_item(
        &self,
        genre: u8,
        detail: u16,
        particular: u16,
        level: i32,
    ) -> Result<String, &'static str> {
        match genre {
            ITEM_GENRE_MEDICINE => {
                let d = u8::try_from(detail).map_err(|_| "no_potion")?;
                let tpl = self.potion(d, level).ok_or("no_potion")?;
                Ok(tpl.name.clone())
            }
            ITEM_GENRE_TOWNPORTAL => {
                if let Some(tpl) = self.find_simple_item(ITEM_GENRE_TOWNPORTAL, detail, particular) {
                    if tpl.width >= 2 || tpl.height >= 2 {
                        return Err("quickbar_size");
                    }
                    Ok(tpl.name.clone())
                } else {
                    Ok("Thổ Địa Phù".to_string())
                }
            }
            ITEM_GENRE_MAGIC => {
                let tpl = self
                    .find_simple_item(ITEM_GENRE_MAGIC, detail, particular)
                    .ok_or("not_consumable")?;
                if tpl.width >= 2 || tpl.height >= 2 {
                    return Err("quickbar_size");
                }
                if !tpl.quickbar_allowed {
                    return Err("not_quickbar");
                }
                if self.item_script(ITEM_GENRE_MAGIC, detail, particular).is_none() {
                    return Err("not_consumable");
                }
                Ok(tpl.name.clone())
            }
            _ => Err("not_consumable"),
        }
    }

    pub fn resolve_good_price(spec: &ShopGoodSpec, base_price: i32) -> i32 {
        if spec.coin_price > 0 {
            spec.coin_price.saturating_mul(KTC_COIN_TO_SILVER).max(1)
        } else if spec.silver_price > 0 {
            spec.silver_price
        } else {
            base_price.max(1)
        }
    }

    /// Build a non-medicine item instance (equipment, TownPortal, questkey, magicscript) directly from `goods_id`.
    /// Returns `(ItemInstance, unit_price)`.
    pub fn make_good_instance(&self, goods_id: usize, uid: u32) -> Option<(ItemInstance, i32)> {
        let spec = *self.good_spec(goods_id)?;
        match spec.genre {
            ITEM_GENRE_EQUIP => {
                let tpl = self.find_equip_template(spec.detail, spec.particular, spec.level)?;
                let unit_price = Self::resolve_good_price(&spec, tpl.price);
                let durability = if tpl.max_durability > 0 {
                    tpl.max_durability
                } else {
                    -1
                };
                Some((
                    Self::stamped(self, ItemInstance {
                        uid,
                        name: tpl.name.clone(),
                        genre: ITEM_GENRE_EQUIP,
                        count: 1,
                        detail: tpl.detail as u16,
                        particular: tpl.particular as u16,
                        series: spec.series.min(4),
                        level: tpl.level,
                        req_level: tpl.req_level,
                        req_sex: tpl.req_sex,
                        req_str: tpl.req_str,
                        req_dex: tpl.req_dex,
                        req_vit: tpl.req_vit,
                        req_eng: tpl.req_eng,
                        req_series: tpl.req_series,
                        req_faction: tpl.req_faction,
                        quality: 0,
                        price: tpl.price,
                        icon: tpl.icon.clone(),
                        obj_idx: tpl.obj_idx,
                        min_dmg: tpl.min_dmg,
                        max_dmg: tpl.max_dmg,
                        defense: tpl.defense,
                        attack_rating_pct: 0,
                        durability,
                        max_durability: tpl.max_durability,
                        width: tpl.width,
                        height: tpl.height,
                        grid_x: u8::MAX,
                        grid_y: u8::MAX,
                        grid_tab: 0,
                        gold_id: 0,
                        ma_levels: [0; 6],
                        gold_set_id: 0,
                        gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
                        magic: Vec::new(),
                        magic_times: Vec::new(),
                        forbit_sell: false,
                        stack: StackRule::NONE,
                    }),
                    unit_price,
                ))
            }
            ITEM_GENRE_QUEST | ITEM_GENRE_TOWNPORTAL | ITEM_GENRE_MAGIC => {
                let tpl = self.find_simple_item(spec.genre, spec.detail, spec.particular)?;
                let unit_price = Self::resolve_good_price(&spec, tpl.price);
                Some((
                    Self::stamped(self, ItemInstance {
                        uid,
                        name: tpl.name.clone(),
                        genre: tpl.genre,
                        count: 1,
                        detail: tpl.detail,
                        particular: tpl.particular,
                        series: 0,
                        level: spec.level.max(1),
                        req_level: 1,
                        req_sex: None,
                        req_str: 0,
                        req_dex: 0,
                        req_vit: 0,
                        req_eng: 0,
                        req_series: None,
                        req_faction: None,
                        quality: 0,
                        price: tpl.price,
                        icon: tpl.icon.clone(),
                        obj_idx: tpl.obj_idx,
                        min_dmg: 0,
                        max_dmg: 0,
                        defense: 0,
                        attack_rating_pct: 0,
                        durability: -1,
                        max_durability: 0,
                        width: tpl.width,
                        height: tpl.height,
                        grid_x: u8::MAX,
                        grid_y: u8::MAX,
                        grid_tab: 0,
                        gold_id: 0,
                        ma_levels: [0; 6],
                        gold_set_id: 0,
                        gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
                        magic: Vec::new(),
                        magic_times: Vec::new(),
                        forbit_sell: false,
                        stack: StackRule::NONE,
                    }),
                    unit_price,
                ))
            }
            _ => None,
        }
    }

    pub fn potion(&self, detail: u8, level: i32) -> Option<&PotionTemplate> {
        self.potions
            .iter()
            .find(|p| p.detail == detail && p.level == level)
    }

    /// Rolls 0..=6 magic attributes for an equipment template from `magicattrib.txt`.
    ///
    /// SHXT 2006 drop-rate tables specify `MagicRate=1` as a 1x base multiplier rather than
    /// the legacy `g_Random(1)` divisor, so `magic_rate == 1` maps to the classic 3-way (2/3)
    /// continuation chance per slot. When `luck > 0` (e.g. Lua `AddItem(..., luck)`), at least
    /// `min_lines` attributes are rolled so quest rewards receive genuine blue affixes.
    fn roll_equip_magic(
        &self,
        tpl: &ItemTemplate,
        series: u8,
        magic_rate: u64,
        luck: i32,
        seed: u64,
    ) -> Vec<MagicLine> {
        self.roll_equip_magic_with_levels(tpl, series, magic_rate, luck, None, seed)
    }

    fn roll_equip_magic_with_levels(
        &self,
        tpl: &ItemTemplate,
        series: u8,
        magic_rate: u64,
        luck: i32,
        magic_levels: Option<[i32; 6]>,
        seed: u64,
    ) -> Vec<MagicLine> {
        let mut magic: Vec<MagicLine> = Vec::new();
        // `magicattrib.txt` only defines drop rates for details 0..=9 (not horses detail=10).
        if self.magic_rows.is_empty() || (tpl.detail as usize) >= 10 {
            return magic;
        }
        let detail_idx = tpl.detail as usize;

        let roll_range = |seed: u64, tag: u64, slot: u64, vmin: i32, vmax: i32| -> i32 {
            let hi = vmax.max(vmin);
            let span = (hi as i64 - vmin as i64 + 1).max(1) as u64;
            vmin + (splitmix(seed ^ tag ^ slot.wrapping_mul(0x94D0_49BB)) % span) as i32
        };

        // Mirrors `KItemGenerator::Gen_MagicAttrib` (`jx_linux_y` `0x08072a10`, SHXT `nGameVersion < 2`):
        // - slot even = prefix (`1`), slot odd = postfix (`0`)
        // - `nDecide = g_Random(100) / (nLucky / 5 + 1)`
        // - filter `m_DropRate[nType] > nDecide`, `req_level <= ma_lv`, matching series, not duplicate
        // - uniform pick from filtered candidates; stop if none match
        // - roll all 3 params independently in `[min, max]`
        let pick_slot = |slot: u64, ma_lv: i32, existing: &[MagicLine]| -> Option<MagicLine> {
            let want_prefix = (slot & 1) == 0;
            let luck_div = (luck.max(0) / 5 + 1) as u64;
            let n_decide = ((splitmix(seed ^ 0x4445_4349 ^ slot.wrapping_mul(0x517C_C1B7)) % 100)
                / luck_div) as i32;
            let rows: Vec<&MagicAttrRow> = self
                .magic_rows
                .iter()
                .filter(|m| {
                    m.is_prefix == want_prefix
                        && m.drop_rates[detail_idx] > n_decide
                        && m.req_level <= ma_lv
                        && (m.series_req.is_none() || m.series_req == Some(series))
                        && !existing.iter().any(|e| e.attr_id == m.attr_id)
                })
                .collect();
            if rows.is_empty() {
                return None;
            }
            let idx = (splitmix(seed ^ 0x5745_4947 ^ slot.wrapping_mul(0x517C_C1B7)) as usize)
                % rows.len();
            let row = rows[idx];
            let val = roll_range(seed, 0x5641_4C55, slot, row.min_val, row.max_val);
            let _val2 = roll_range(seed, 0x5641_4C32, slot, row.min_val2, row.max_val2);
            let param3 = roll_range(seed, 0x5641_4C33, slot, row.min_val3, row.max_val3);
            Some(MagicLine {
                attr_id: row.attr_id,
                val,
                param3,
            })
        };

        if let Some(levels) = magic_levels {
            for (slot_idx, &raw_lv) in levels.iter().enumerate() {
                if raw_lv <= 0 {
                    break;
                }
                let ma_lv = raw_lv.clamp(1, 10);
                let Some(line) = pick_slot(slot_idx as u64, ma_lv, &magic) else {
                    break;
                };
                magic.push(line);
            }
            return magic;
        }

        // Intentional deviation documented in #65: all drop tables have `MagicRate=1`,
        // which would never roll magic items under raw `g_Random(1)`. Treat `1` as 2/3 continue.
        let eff_rate: u64 = if magic_rate == 1 { 3 } else { magic_rate };
        if eff_rate <= 1 {
            return magic;
        }

        let base_ma_lv = tpl.level.clamp(1, 10);
        for slot in 0..6u64 {
            if splitmix(
                seed ^ 0x4D41_4749 ^ (slot.wrapping_add(1).wrapping_mul(0x9E37_79B9)),
            ) % eff_rate
                == 0
            {
                break;
            }
            let Some(line) = pick_slot(slot, base_ma_lv, &magic) else {
                break;
            };
            magic.push(line);
        }
        magic
    }

    /// Required level after the visible lines that lower it.
    fn reduced_req_level(base: i32, magic: &[MagicLine]) -> i32 {
        magic
            .iter()
            .step_by(2)
            .filter(|line| line.attr_id == 42)
            .fold(base, |req, line| (req * (100 - line.val).max(10) / 100).max(1))
    }

    pub fn build_equip_instance(
        tpl: &ItemTemplate,
        series: u8,
        mut magic: Vec<MagicLine>,
        uid: u32,
    ) -> ItemInstance {
        let seed = splitmix(u64::from(uid) ^ 0x4241_5345_524F_4C4C);
        let roll_base = |tag: u64, (vmin, vmax): (i32, i32)| -> i32 {
            let hi = vmax.max(vmin);
            let span = (hi as i64 - vmin as i64 + 1).max(1) as u64;
            vmin + (splitmix(seed ^ tag) % span) as i32
        };
        let min_dmg = roll_base(1, tpl.min_dmg_range);
        let max_dmg = roll_base(2, tpl.max_dmg_range).max(min_dmg);
        let defense = roll_base(3, tpl.defense_range);
        let max_durability = roll_base(4, tpl.max_durability_range);
        let attack_rating_pct = roll_base(5, tpl.attack_rating_pct_range);
        // Horses (`detail == 10`) never roll magic lines; store their SHXT base attributes in `magic`.
        if tpl.detail == 10 && magic.is_empty() && !tpl.base_attribs.is_empty() {
            for (i, &(attr_id, vmin, vmax)) in tpl.base_attribs.iter().enumerate() {
                let val = roll_base(0x100 + i as u64, (vmin, vmax));
                magic.push(MagicLine { attr_id, val, param3: 0 });
            }
        }
        let req_level = Self::reduced_req_level(tpl.req_level, &magic);
        let quality = if tpl.detail == 10 || magic.is_empty() { 0 } else { 1 };
        // Mirrors `KItemGenerator::Gen_Equipment` (`jx_linux_y` `0x08072df0`): keep template base price.
        let price = tpl.price;
        let indestructible = magic.iter().any(|m| m.attr_id == 43);
        let durability = if max_durability > 0 && !indestructible {
            max_durability
        } else {
            -1
        };

        let magic_level_sum: i32 = if tpl.detail == 10 {
            0
        } else {
            magic.iter().map(|_| tpl.level.clamp(1, 10)).sum()
        };
        ItemInstance {
            uid,
            name: tpl.name.clone(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: tpl.detail as u16,
            particular: tpl.particular as u16,
            series: series.min(4),
            level: tpl.level,
            req_level,
            req_sex: tpl.req_sex,
            req_str: tpl.req_str,
            req_dex: tpl.req_dex,
            req_vit: tpl.req_vit,
            req_eng: tpl.req_eng,
            req_series: tpl.req_series,
            req_faction: tpl.req_faction,
            quality,
            price,
            icon: tpl.icon.clone(),
            obj_idx: tpl.obj_idx,
            min_dmg,
            max_dmg,
            defense,
            attack_rating_pct,
            durability,
            max_durability,
            width: tpl.width,
            height: tpl.height,
            grid_x: u8::MAX,
            grid_y: u8::MAX,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum,
            base_price: tpl.price,
            magic,
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: StackRule::NONE,
        }
    }

    /// Roll a random blue magic equipment item of `(detail, level, series)` with max magic levels.
    pub fn roll_random_blue(&self, detail: u8, level: i32, series: u8, uid: u32) -> Option<ItemInstance> {
        let templates: Vec<_> = self.templates.iter()
            .filter(|tpl| tpl.detail == detail && tpl.level == level)
            .collect();
        let seed = splitmix(u64::from(uid));
        let tpl = templates.get((seed as usize).checked_rem(templates.len())?)?;
        let series = series.min(4);
        let magic = self.roll_equip_magic_with_levels(tpl, series, 0, 0, Some([level; 6]), seed);
        (!magic.is_empty()).then(|| Self::stamped(self, Self::build_equip_instance(tpl, series, magic, uid)))
    }

    /// Valid `magicattrib.txt` rows for a blue equipment slot (`slot_idx` in `0..=5`):
    /// - Even slots (`0, 2, 4` -> lines 1, 3, 5) allow prefix (`is_prefix == true`).
    /// - Odd slots (`1, 3, 5` -> lines 2, 4, 6 — hidden) allow suffix (`is_prefix == false`) matching `series`.
    /// - Requires `drop_rates[detail] > 0` for `detail in 0..=9`.
    pub fn valid_magic_rows_for_slot(&self, detail: u8, slot_idx: usize, series: u8) -> Vec<&MagicAttrRow> {
        if detail > 9 || slot_idx > 5 {
            return Vec::new();
        }
        let detail_idx = detail as usize;
        let want_prefix = (slot_idx & 1) == 0;
        let series = series.min(4);
        let mut rows: Vec<&MagicAttrRow> = self
            .magic_rows
            .iter()
            .filter(|m| {
                m.is_prefix == want_prefix
                    && m.drop_rates[detail_idx] > 0
                    && (m.series_req.is_none() || m.series_req == Some(series))
            })
            .collect();
        rows.sort_by_key(|m| (m.attr_id, m.req_level));
        rows
    }

    /// Build a custom blue equipment item with up to 6 caller-chosen magic lines
    /// `(attr_id, req_level, val)`. Enforces prefix/suffix parity, series constraint,
    /// no duplicate `attr_id`, fixed template series (when present), and `[min, max]` clamping.
    pub fn build_custom_blue_equip(
        &self,
        detail: u8,
        particular: u8,
        level: i32,
        series: u8,
        lines: &[(u16, i32, i32)],
        uid: u32,
    ) -> Result<ItemInstance, &'static str> {
        if detail > 9 {
            return Err("invalid_detail");
        }
        let tpl = self
            .find_equip_template(u16::from(detail), u16::from(particular), level)
            .ok_or("template_not_found")?;
        let eff_series = tpl.req_series.unwrap_or(series).min(4);
        let mut magic = Vec::with_capacity(lines.len().min(6));
        for (slot_idx, &(attr_id, req_level, val)) in lines.iter().take(6).enumerate() {
            if magic.iter().any(|m: &MagicLine| m.attr_id == attr_id) {
                return Err("duplicate_attr");
            }
            let valid = self.valid_magic_rows_for_slot(detail, slot_idx, eff_series);
            let row = valid
                .into_iter()
                .find(|r| r.attr_id == attr_id && r.req_level == req_level)
                .ok_or("invalid_magic_line")?;
            let (lo, hi) = (row.min_val.min(row.max_val), row.min_val.max(row.max_val));
            let (p3_lo, p3_hi) = (row.min_val3.min(row.max_val3), row.min_val3.max(row.max_val3));
            let clamped_val = val.clamp(lo, hi);
            let param3 = p3_hi.max(p3_lo);
            magic.push(MagicLine {
                attr_id,
                val: clamped_val,
                param3,
            });
        }
        Ok(Self::build_equip_instance(tpl, eff_series, magic, uid))
    }

    /// Roll a custom blue equipment item with up to 6 random valid attributes
    /// (prefix on even slots 0/2/4, series-matched suffix on odd slots 1/3/5, no duplicates),
    /// each taking the **highest `req_level` tier** and **maximum value** (`max(min, max)`).
    pub fn roll_random_blue_max_6(
        &self,
        detail: u8,
        particular: u8,
        level: i32,
        series: u8,
        uid: u32,
        seed: u64,
    ) -> Result<ItemInstance, &'static str> {
        if detail > 9 {
            return Err("invalid_detail");
        }
        let tpl = self
            .find_equip_template(u16::from(detail), u16::from(particular), level)
            .ok_or("template_not_found")?;
        let eff_series = tpl.req_series.unwrap_or(series).min(4);
        let mut magic: Vec<MagicLine> = Vec::with_capacity(6);
        for slot_idx in 0..6 {
            let candidates = self.valid_magic_rows_for_slot(detail, slot_idx, eff_series);
            let mut attr_ids: Vec<u16> = Vec::new();
            for row in &candidates {
                if !magic.iter().any(|m| m.attr_id == row.attr_id) && !attr_ids.contains(&row.attr_id) {
                    attr_ids.push(row.attr_id);
                }
            }
            if attr_ids.is_empty() {
                break;
            }
            let pick_idx =
                (splitmix(seed ^ (slot_idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) as usize)
                    % attr_ids.len();
            let chosen_attr = attr_ids[pick_idx];
            let Some(best_row) = candidates
                .into_iter()
                .filter(|r| r.attr_id == chosen_attr)
                .max_by_key(|r| r.req_level)
            else {
                break;
            };
            let val = best_row.min_val.max(best_row.max_val);
            let param3 = best_row.min_val3.max(best_row.max_val3);
            magic.push(MagicLine {
                attr_id: best_row.attr_id,
                val,
                param3,
            });
        }
        if magic.is_empty() {
            return Err("no_magic_rows");
        }
        Ok(Self::build_equip_instance(tpl, eff_series, magic, uid))
    }

    /// The line of one row of `magicattriblevel.txt`, and the level of that row.
    fn roll_enchase_line(&self, lv: i16, slot: usize, seed: u64) -> Option<(MagicLine, i32)> {
        let row = self.enchase_rows.get(usize::try_from(lv).ok()?.checked_sub(1)?)?;
        let roll = |tag: u64, (min, max): (i32, i32)| {
            let span = (i64::from(max) - i64::from(min)).max(0) as u64 + 1;
            min + (splitmix(seed ^ tag ^ (slot as u64 + 1).wrapping_mul(0x94D0_49BB)) % span) as i32
        };
        let line =
            MagicLine { attr_id: row.attr_id, val: roll(0x5641_4C55, row.p1), param3: roll(0x5641_4C33, row.p3) };
        Some((line, row.level))
    }

    /// Huyền Tinh or an ore of the enchasing system; `attr` is the attribute ID that it carries.
    pub fn make_ore(&self, detail: u16, particular: u16, level: i32, series: u8, attr: i16, uid: u32) -> Option<ItemInstance> {
        let mut item = self.make_lua_item(ITEM_GENRE_MAGIC, detail, particular, level, 0, uid)?;
        item.series = series.min(4);
        item.ma_levels[0] = attr;
        Some(item)
    }

    /// The purple item that `src` becomes with `levels`. The original makes it again from the
    /// random seed of `src`, so the base values and the lines that were there stay the same.
    pub fn enchase_from(&self, src: &ItemInstance, levels: [i16; 6], uid: u32) -> Option<ItemInstance> {
        let tpl = self.find_equip_template(src.detail, src.particular, src.level)?;
        let mut item = self.build_purple(tpl, src.series, levels, splitmix(u64::from(uid) ^ 0x454E_4348), uid)?;
        item.min_dmg = src.min_dmg;
        item.max_dmg = src.max_dmg;
        item.defense = src.defense;
        item.attack_rating_pct = src.attack_rating_pct;
        item.max_durability = src.max_durability;
        if item.durability >= 0 {
            item.durability = item.max_durability;
        }
        if src.quality == QUALITY_PURPLE {
            for (slot, line) in item.magic.iter_mut().enumerate() {
                if let Some(old) = src.magic.get(slot).filter(|_| src.ma_levels[slot] == levels[slot]) {
                    *line = *old;
                }
            }
            item.req_level = Self::reduced_req_level(tpl.req_level, &item.magic);
        }
        self.stamp_forbit_sell(&mut item);
        Some(item)
    }

    /// `KItemGenerator::Gen_EnchasableEquipment` (`jx_linux_y` `0x08073120`): a plain item whose
    /// lines are the rows named by `levels`. The first empty slot ends the lines.
    pub fn build_purple(
        &self,
        tpl: &ItemTemplate,
        series: u8,
        levels: [i16; 6],
        seed: u64,
        uid: u32,
    ) -> Option<ItemInstance> {
        if tpl.detail >= 10 {
            return None;
        }
        let mut magic = Vec::new();
        let mut level_sum = 0;
        for (slot, &lv) in levels.iter().enumerate().take_while(|(_, lv)| **lv > 0) {
            let (line, level) = self.roll_enchase_line(lv, slot, seed)?;
            magic.push(line);
            level_sum += level;
        }
        let mut item = Self::build_equip_instance(tpl, series, magic, uid);
        item.quality = QUALITY_PURPLE;
        item.ma_levels = levels;
        item.magic_level_sum = level_sum;
        Some(Self::stamped(self, item))
    }

    /// Different rows for the six slots, visible and hidden in turn, each of a random level.
    /// Fewer than six when no row is left for a slot.
    fn pick_enchase_rows(&self, seed: u64, fits: impl Fn(&EnchaseRow) -> bool) -> Vec<(i16, u16)> {
        let mut picked: Vec<(i16, u16)> = Vec::new();
        for slot in 0..6 {
            let rows: Vec<(i16, u16)> = (1..)
                .zip(&self.enchase_rows)
                .filter(|(_, r)| {
                    r.is_prefix == (slot % 2 == 0) && picked.iter().all(|(_, used)| *used != r.attr_id) && fits(r)
                })
                .map(|(row, r)| (row, r.attr_id))
                .collect();
            let pick = splitmix(seed ^ (slot as u64 + 1).wrapping_mul(0x517C_C1B7)) as usize;
            // Every attribute has the same number of rows, so this is fair between attributes.
            let Some(n) = pick.checked_rem(rows.len()) else {
                break;
            };
            picked.push(rows[n]);
        }
        picked
    }

    fn random_enchase_levels(&self, tpl: &ItemTemplate, series: u8, seed: u64) -> Option<[i16; 6]> {
        let rows = self.pick_enchase_rows(seed, |r| r.fits(tpl.detail.into(), tpl.particular.into(), series));
        let levels: Vec<i16> = rows.into_iter().map(|(row, _)| row).collect();
        levels.try_into().ok()
    }

    /// Attribute ores for the 6 slots of any item of one kind, first slot first.
    pub fn roll_matching_ores(
        &self,
        detail: u8,
        level: i32,
        series: u8,
        ore_particular_base: u16,
        mut next_uid: impl FnMut() -> u32,
    ) -> Vec<ItemInstance> {
        let kinds: std::collections::BTreeSet<u8> =
            self.templates.iter().filter(|t| t.detail == detail).map(|t| t.particular).collect();
        let seed = splitmix(u64::from(next_uid()) ^ 0x4F52_4553);
        let rows = self.pick_enchase_rows(seed, |r| kinds.iter().all(|p| r.fits(detail.into(), (*p).into(), series)));
        (ore_particular_base..)
            .zip(rows)
            .filter_map(|(kind, (_, attr))| self.make_ore(1, kind, level, series, attr as i16, next_uid()))
            .collect()
    }

    /// Roll a 4-to-6-line purple equipment instance for a specific template (preserving weapon kind / level).
    pub fn roll_purple_for_template(
        &self,
        tpl: &ItemTemplate,
        series: u8,
        seed: u64,
        uid: u32,
    ) -> Option<ItemInstance> {
        let series = series.min(4);
        let turn = (splitmix(seed) % 5) as u8;
        let lines = 4 + (splitmix(seed ^ 0x4C49_4E45) % 3) as usize;
        std::iter::once(series).chain((0..5).map(|i| (turn + i) % 5)).find_map(|s| {
            let mut levels = self.random_enchase_levels(tpl, s, seed)?;
            for slot in levels.iter_mut().skip(lines) {
                *slot = 0;
            }
            self.build_purple(tpl, s, levels, seed, uid)
        })
    }

    /// A random purple item of `(detail, level)`: six rolled lines, or six empty slots.
    /// Kim and Mộc armour have only two hidden lines, so a full item takes the asked
    /// element when it can and another one when it cannot.
    pub fn roll_random_purple(
        &self,
        detail: u8,
        level: i32,
        series: u8,
        filled: bool,
        uid: u32,
    ) -> Option<ItemInstance> {
        let templates: Vec<_> =
            self.templates.iter().filter(|tpl| tpl.detail == detail && tpl.level == level).collect();
        let seed = splitmix(u64::from(uid) ^ 0x5055_5250);
        let tpl = templates.get((seed as usize).checked_rem(templates.len())?)?;
        let series = series.min(4);
        if !filled {
            return self.build_purple(tpl, series, [-1; 6], seed, uid);
        }
        let turn = (splitmix(seed) % 5) as u8;
        std::iter::once(series).chain((0..5).map(|i| (turn + i) % 5)).find_map(|series| {
            let levels = self.random_enchase_levels(tpl, series, seed)?;
            self.build_purple(tpl, series, levels, seed, uid)
        })
    }

    /// Builds an `ItemInstance` from Lua `AddItem(genre, detail, particular, level, series, luck)` parameters.
    pub fn make_lua_item(
        &self,
        genre: u8,
        detail: u16,
        particular: u16,
        level: i32,
        series: u8,
        uid: u32,
    ) -> Option<ItemInstance> {
        self.make_lua_item_with_luck(genre, detail, particular, level, series, 0, uid)
    }

    /// Builds an `ItemInstance` from Lua `AddItem(genre, detail, particular, level, series, luck)`,
    /// rolling blue magic attributes when `genre == ITEM_GENRE_EQUIP` and `luck > 0`.
    pub fn make_lua_item_with_luck(
        &self,
        genre: u8,
        detail: u16,
        particular: u16,
        level: i32,
        series: u8,
        luck: i32,
        uid: u32,
    ) -> Option<ItemInstance> {
        self.make_lua_item_with_levels(genre, detail, particular, level, series, luck, None, uid)
    }

    /// Builds an `ItemInstance` from Lua `AddItem(genre, detail, particular, level, series, luck, ma0..ma5)`,
    /// honoring explicit magic-attribute levels (`nItemLevel[0..6]`) per JX1 `KItemGenerator::Gen_MagicAttrib`.
    pub fn make_lua_item_with_levels(
        &self,
        genre: u8,
        detail: u16,
        particular: u16,
        level: i32,
        series: u8,
        luck: i32,
        magic_levels: Option<[i32; 6]>,
        uid: u32,
    ) -> Option<ItemInstance> {
        let item = match genre {
            ITEM_GENRE_EQUIP => {
                let tpl = self.find_equip_template(detail, particular, level.max(1))?;
                let seed = (uid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ ((detail as u64) << 16)
                    ^ ((particular as u64) << 8)
                    ^ (luck as u64);
                let has_explicit_ma = magic_levels.is_some_and(|lv| lv[0] > 0);
                // Mirrors `jx_linux_y::_lua_NewItem` (`0x0812d650`): 6-arg `AddItem` passes
                // `nMagicLevel = [0; 6]`, so luck alone never creates magic lines without `ma0..ma5`.
                let magic = if has_explicit_ma {
                    self.roll_equip_magic_with_levels(tpl, series.min(4), 0, luck, magic_levels, seed)
                } else {
                    Vec::new()
                };
                Some(Self::build_equip_instance(tpl, series.min(4), magic, uid))
            }
            ITEM_GENRE_MEDICINE => {
                self.make_potion(uid, detail.min(255) as u8, level.max(1), 1)
            }
            ITEM_GENRE_QUEST | ITEM_GENRE_TOWNPORTAL | ITEM_GENRE_MAGIC => {
                let tpl = self.find_simple_item(genre, detail, particular)?;
                Some(ItemInstance {
                    uid,
                    name: tpl.name.clone(),
                    genre: tpl.genre,
                    count: 1,
                    detail: tpl.detail,
                    particular: tpl.particular,
                    series: series.min(4),
                    level: level.max(1),
                    req_level: 1,
                    req_sex: None,
                    req_str: 0,
                    req_dex: 0,
                    req_vit: 0,
                    req_eng: 0,
                    req_series: None,
                    req_faction: None,
                    quality: 0,
                    price: tpl.price,
                    icon: tpl.icon.clone(),
                    obj_idx: tpl.obj_idx,
                    min_dmg: 0,
                    max_dmg: 0,
                    defense: 0,
                    attack_rating_pct: 0,
                    durability: -1,
                    max_durability: 0,
                    width: tpl.width,
                    height: tpl.height,
                    grid_x: u8::MAX,
                    grid_y: u8::MAX,
                    grid_tab: 0,
                    gold_id: 0,
                    ma_levels: [0; 6],
                    gold_set_id: 0,
                    gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
                    magic: Vec::new(),
                    magic_times: Vec::new(),
                    forbit_sell: false,
                    stack: StackRule::NONE,
                })
            }
            _ => None,
        }?;
        Some(Self::stamped(self, item))
    }

    pub fn make_potion(&self, uid: u32, detail: u8, level: i32, count: u16) -> Option<ItemInstance> {
        let tpl = self.potion(detail, level)?;
        let _ = count;
        Some(Self::stamped(self, ItemInstance {
            uid,
            name: tpl.name.clone(),
            genre: ITEM_GENRE_MEDICINE,
            count: 1,
            detail: tpl.detail as u16,
            particular: 0,
            series: 0,
            level: tpl.level,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: tpl.price,
            icon: tpl.icon.clone(),
            obj_idx: tpl.obj_idx,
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
            base_price: 0,
            magic: tpl
                .effects
                .iter()
                .map(|e| MagicLine {
                    attr_id: e.attr_id,
                    val: e.rate,
                    param3: 0,
                })
                .collect(),
            magic_times: tpl.effects.iter().map(|e| e.frames).collect(),
            forbit_sell: false,
            stack: StackRule::NONE,
        }))
    }

    /// Build a Hoàng Kim equipment instance from `settings/item/004/goldequip.txt` +
    /// `settings/item/004/magicattrib_ge.txt` (`gold_id` is 1-based, matching `AddGoldItem(0, gold_id)`).
    /// Rolls each magic line uniformly in `[p1_min, p1_max]` using `(seed, slot)`.
    pub fn make_gold_equip_by_id(&self, gold_id: i32, uid: u32, seed: u64) -> Option<ItemInstance> {
        if gold_id <= 0 {
            return None;
        }
        let tpl = self.gold_equips.get((gold_id - 1) as usize)?;
        let mut magic = Vec::with_capacity(6);
        for (slot, &idx) in tpl.magic_indices.iter().enumerate() {
            if idx <= 0 {
                continue;
            }
            let Some(row) = self.gold_magic_rows.get((idx - 1) as usize) else {
                continue;
            };
            if row.attr_id == 0 {
                continue;
            }
            let roll_range = |lo_raw: i32, hi_raw: i32, salt: u64| -> i32 {
                let lo = lo_raw.min(hi_raw);
                let hi = lo_raw.max(hi_raw);
                if lo == hi {
                    lo
                } else {
                    let span = (hi as i64 - lo as i64) as u64 + 1;
                    lo + (splitmix(seed ^ salt) % span) as i32
                }
            };
            let val = roll_range(
                row.p1_min,
                row.p1_max,
                ((slot as u64) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            );
            let param3 = roll_range(
                row.p3_min,
                row.p3_max,
                ((slot as u64) + 17).wrapping_mul(0xBF58_476D_1CE4_E5B9),
            );
            magic.push(MagicLine {
                attr_id: row.attr_id,
                val,
                param3,
            });
        }
        let durability = if tpl.max_durability > 0 {
            tpl.max_durability
        } else {
            -1
        };
        Some(ItemInstance {
            uid,
            name: tpl.name.clone(),
            genre: tpl.genre,
            count: 1,
            detail: tpl.detail,
            particular: tpl.particular,
            series: tpl.series,
            level: tpl.level,
            req_level: tpl.req_level,
            req_sex: tpl.req_sex,
            req_str: tpl.req_str,
            req_dex: tpl.req_dex,
            req_vit: tpl.req_vit,
            req_eng: tpl.req_eng,
            req_series: tpl.req_series,
            req_faction: tpl.req_faction,
            quality: 2,
            price: tpl.price,
            icon: tpl.icon.clone(),
            obj_idx: tpl.obj_idx,
            min_dmg: tpl.min_dmg,
            max_dmg: tpl.max_dmg,
            defense: tpl.defense,
            attack_rating_pct: tpl.attack_rating_pct,
            durability,
            max_durability: tpl.max_durability,
            width: tpl.width.max(1),
            height: tpl.height.max(1),
            grid_x: u8::MAX,
            grid_y: u8::MAX,
            grid_tab: 0,
            gold_id: tpl.gold_id,
            ma_levels: [0; 6],
            gold_set_id: tpl.set_id,
            gold_set_total: tpl.set_total,
            magic_level_sum: 0,
            base_price: tpl.price,
            magic,
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: StackRule::NONE,
        }).map(|it| Self::stamped(self, it))
    }

    /// Stamp `forbit_sell` from the first matching `forbititem.ini` row.
    pub fn stamp_forbit_sell(&self, it: &mut ItemInstance) {
        it.forbit_sell = self
            .forbit_rules
            .iter()
            .find(|rule| rule.matches(it))
            .is_some_and(|rule| rule.forbit_sell);
    }

    /// Stamp `stack` from the matching `SimpleItemTemplate` (`*_stack.txt`).
    pub fn stamp_stack_rule(&self, it: &mut ItemInstance) {
        it.stack = self
            .find_simple_item(it.genre, it.detail, it.particular)
            .map(|tpl| tpl.stack)
            .unwrap_or(StackRule::NONE);
    }

    fn stamped(self_catalog: &ItemCatalog, mut it: ItemInstance) -> ItemInstance {
        self_catalog.stamp_forbit_sell(&mut it);
        self_catalog.stamp_stack_rule(&mut it);
        it
    }

    pub fn hydrate_item(&self, it: &mut ItemInstance) {
        if it.genre == ITEM_GENRE_MEDICINE {
            it.width = 1;
            it.height = 1;
            self.hydrate_medicine(it);
            self.stamp_forbit_sell(it);
            self.stamp_stack_rule(it);
            return;
        }
        // Older saved horses can have no magic lines. Restore only an exact
        // template match and never overwrite persisted attributes.
        if it.genre == ITEM_GENRE_EQUIP && it.detail == 10 && it.magic.is_empty() {
            if let Some(tpl) = self.templates.iter().find(|tpl| {
                tpl.detail == 10 && tpl.particular == it.particular as u8 && tpl.level == it.level
            }) {
                it.magic = tpl
                    .base_attribs
                    .iter()
                    .map(|&(attr_id, min, max)| MagicLine { attr_id, val: (min + max) / 2, param3: 0 })
                    .collect();
            }
        }
        if it.genre == ITEM_GENRE_EQUIP && it.gold_id > 0 {
            if let Some(ge) = self.gold_equips.get((it.gold_id - 1) as usize) {
                it.gold_set_id = ge.set_id;
                it.gold_set_total = ge.set_total;
                if it.attack_rating_pct == 0 {
                    it.attack_rating_pct = ge.attack_rating_pct;
                }
                if it.req_str == 0 {
                    it.req_str = ge.req_str;
                }
                if it.req_dex == 0 {
                    it.req_dex = ge.req_dex;
                }
                if it.req_vit == 0 {
                    it.req_vit = ge.req_vit;
                }
                if it.req_eng == 0 {
                    it.req_eng = ge.req_eng;
                }
                if it.req_series.is_none() {
                    it.req_series = ge.req_series;
                }
                if it.req_faction.is_none() {
                    it.req_faction = ge.req_faction;
                }
                if it.icon.is_empty() && !ge.icon.is_empty() {
                    it.icon = ge.icon.clone();
                }
                it.width = ge.width.max(1);
                it.height = ge.height.max(1);
                if it.max_durability == 0 && ge.max_durability > 0 {
                    it.max_durability = ge.max_durability;
                    if it.durability < 0 {
                        it.durability = ge.max_durability;
                    }
                }
                self.stamp_forbit_sell(it);
                return;
            }
        }
        if it.genre == ITEM_GENRE_EQUIP {
            let tpl = if it.detail < 10 {
                let d8 = it.detail as u8;
                let p8 = it.particular.min(255) as u8;
                self.templates
                    .iter()
                    .find(|t| t.detail == d8 && t.name == it.name)
                    .or_else(|| {
                        self.templates.iter().find(|t| {
                            t.detail == d8 && t.particular == p8 && t.level == it.level
                        })
                    })
                    .or_else(|| {
                        self.templates
                            .iter()
                            .find(|t| t.detail == d8 && t.level == it.level)
                    })
            } else {
                None
            };
            if let Some(tpl) = tpl {
                // Keep Gold item (quality == 2) names intact; sync legacy/stale names from catalog.
                if it.quality != 2 && !tpl.name.is_empty() && it.name != tpl.name {
                    it.name = tpl.name.clone();
                }
                if it.max_durability == 0 && tpl.max_durability > 0 {
                    it.max_durability = tpl.max_durability;
                    if it.durability < 0 {
                        it.durability = if it.is_indestructible() {
                            -1
                        } else {
                            tpl.max_durability
                        };
                    } else {
                        it.durability = it.durability.min(it.max_durability);
                    }
                }
                if it.width <= 1 && it.height <= 1 && (tpl.width > 1 || tpl.height > 1) {
                    it.width = tpl.width;
                    it.height = tpl.height;
                }
            }
            if it.width <= 1 && it.height <= 1 {
                let (dw, dh) = default_item_dims(it.genre, it.detail, it.particular);
                it.width = dw;
                it.height = dh;
            }
            it.width = it.width.clamp(1, BAG_GRID_W as u8);
            it.height = it.height.clamp(1, BAG_GRID_H as u8);
        }
        self.stamp_forbit_sell(it);
        self.stamp_stack_rule(it);
    }

    pub fn hydrate_medicine(&self, it: &mut ItemInstance) {
        if it.genre != ITEM_GENRE_MEDICINE {
            return;
        }
        if let Some(tpl) = self.potion(it.detail as u8, it.level) {
            it.magic = tpl
                .effects
                .iter()
                .map(|e| MagicLine {
                    attr_id: e.attr_id,
                    val: e.rate,
                    param3: 0,
                })
                .collect();
            it.magic_times = tpl.effects.iter().map(|e| e.frames).collect();
            if it.icon.is_empty() {
                it.icon = tpl.icon.clone();
            }
            if it.price <= 0 {
                it.price = tpl.price;
            }
        }
    }

    #[allow(dead_code)]
    pub fn roll_money_drop(npc_level: i16, seed: u64) -> i32 {
        let lv = (npc_level as i32).clamp(1, 100);
        let r = splitmix(seed ^ 0x4D4F_4E45);
        if (r % 100) >= 20 {
            return 0;
        }
        15 + (lv - 1) * 8 + ((r >> 8) % 26) as i32
    }

    /// Rolls ground money according to `[Main] MoneyRate` and `MoneyScale` from the NPC's
    /// drop-rate INI (`npcdroprate.ini` / `armydroprate.ini`), returning `0` when no money drops.
    /// Resolves the active `DropRateTable`: boss/special `DropRateFile` (outside `settings/item/`)
    /// takes priority; otherwise `MapList.ini`'s `<world_id>_NormalDropRate` applies, falling back
    /// to `drop_file` and finally `settings/item/npcdroprate.ini`.
    pub fn resolve_drop_table(
        &self,
        world_id: Option<i32>,
        drop_file: Option<&str>,
    ) -> Option<&DropRateTable> {
        let default_key = if self.default_drop_key.is_empty() {
            "settings/item/npcdroprate.ini".to_string()
        } else {
            normalize_drop_key(&self.default_drop_key)
        };
        let norm_df = drop_file
            .filter(|s| !s.trim().is_empty())
            .map(normalize_drop_key);
        if let Some(ref k) = norm_df {
            if !k.starts_with("settings/item/") {
                if let Some(t) = self.drop_rates.get(k) {
                    return Some(t);
                }
            }
        }
        if let Some(wid) = world_id {
            if let Some(map_key) = self.map_normal_drop_rates.get(&wid) {
                if let Some(t) = self.drop_rates.get(map_key) {
                    return Some(t);
                }
            }
        }
        norm_df
            .and_then(|k| self.drop_rates.get(&k))
            .or_else(|| self.drop_rates.get(&default_key))
    }

    /// Returns `(money_rate, money_scale)` from the resolved drop table.
    pub fn money_drop_params_for_world(&self, world_id: i32, drop_file: Option<&str>) -> (i32, i32) {
        self.resolve_drop_table(Some(world_id), drop_file)
            .map(|t| (t.money_rate.clamp(0, 100), t.money_scale.max(0)))
            .unwrap_or((20, 50))
    }

    /// Exact match to `jx_linux_y::KNpc::LoseMoney` (`0x08097780`):
    /// `nMoney = (pDropRate->nMoneyScale * m_CurrentExperience) / 100` (at default 100% global money rate).
    pub fn roll_money_amount_for_world(
        &self,
        world_id: i32,
        drop_file: Option<&str>,
        npc_exp: i32,
    ) -> i32 {
        let (_, money_scale) = self.money_drop_params_for_world(world_id, drop_file);
        if npc_exp <= 0 || money_scale <= 0 {
            return 0;
        }
        ((money_scale as i64 * npc_exp as i64) / 100).max(0) as i32
    }

    pub fn roll_money_drop_from_file(
        &self,
        drop_file: Option<&str>,
        npc_level: i16,
        seed: u64,
    ) -> i32 {
        self.roll_money_drop_inner(None, drop_file, npc_level, seed)
    }

    #[allow(dead_code)]
    pub fn roll_money_drop_for_world(
        &self,
        world_id: i32,
        drop_file: Option<&str>,
        npc_level: i16,
        seed: u64,
    ) -> i32 {
        self.roll_money_drop_inner(Some(world_id), drop_file, npc_level, seed)
    }

    fn roll_money_drop_inner(
        &self,
        world_id: Option<i32>,
        drop_file: Option<&str>,
        npc_level: i16,
        seed: u64,
    ) -> i32 {
        let table = self.resolve_drop_table(world_id, drop_file);
        let (money_rate, money_scale) = table
            .map(|t| (t.money_rate.clamp(0, 100), t.money_scale.max(1)))
            .unwrap_or((20, 50));
        if money_rate <= 0 {
            return 0;
        }
        let roll_pct = (splitmix(seed ^ 0x4D4F_4E45) % 100) as i32;
        if roll_pct >= money_rate {
            return 0;
        }
        let lv = (npc_level as i32).clamp(1, 100);
        let span = ((lv * money_scale) / 50).max(1) as u64;
        let base = ((lv * money_scale) / 10).max(1);
        let jitter = (splitmix(seed ^ 0x5343_414C) % span) as i32;
        (base + jitter).max(1)
    }

    pub fn roll_equip_drop(&self, npc_level: i16, uid: u32, seed: u64) -> Option<ItemInstance> {
        self.roll_equip_drop_from_file(None, npc_level, uid, seed)
    }

    /// Mirrors `KNpc::LoseSingleItem` (`KNpc.cpp:4920`) + `KItemGenerator::Gen_Equipment`.
    /// Reads `[Main]` and `[1..Count]` from the NPC's `DropRateFile` (defaulting to `npcdroprate.ini`).
    pub fn roll_equip_drop_from_file(
        &self,
        drop_file: Option<&str>,
        npc_level: i16,
        uid: u32,
        seed: u64,
    ) -> Option<ItemInstance> {
        self.roll_equip_drop_inner(None, drop_file, npc_level, None, 0, uid, seed)
    }

    pub fn roll_equip_drop_for_world(
        &self,
        world_id: i32,
        drop_file: Option<&str>,
        npc_level: i16,
        uid: u32,
        seed: u64,
    ) -> Option<ItemInstance> {
        self.roll_equip_drop_inner(Some(world_id), drop_file, npc_level, None, 0, uid, seed)
    }

    pub fn roll_equip_drop_for_world_with_luck_and_series(
        &self,
        world_id: i32,
        drop_file: Option<&str>,
        npc_level: i16,
        npc_series: u8,
        luck: i32,
        uid: u32,
        seed: u64,
    ) -> Option<ItemInstance> {
        self.roll_equip_drop_inner(
            Some(world_id),
            drop_file,
            npc_level,
            Some(npc_series),
            luck.max(0),
            uid,
            seed,
        )
    }

    #[allow(dead_code)]
    pub fn roll_equip_drop_for_world_with_luck(
        &self,
        world_id: i32,
        drop_file: Option<&str>,
        npc_level: i16,
        luck: i32,
        uid: u32,
        seed: u64,
    ) -> Option<ItemInstance> {
        self.roll_equip_drop_inner(Some(world_id), drop_file, npc_level, None, luck.max(0), uid, seed)
    }

    fn roll_equip_drop_inner(
        &self,
        world_id: Option<i32>,
        drop_file: Option<&str>,
        npc_level: i16,
        npc_series: Option<u8>,
        luck: i32,
        uid: u32,
        seed: u64,
    ) -> Option<ItemInstance> {
        let table = self.resolve_drop_table(world_id, drop_file);

        let (tpl, magic_rate) = if let Some(table) = table {
            let n_rand = (splitmix(seed ^ 0x4954_454D) % (table.rand_range as u64)) as i32;
            let mut acc = 0i32;
            let mut chosen: Option<DropItemParam> = None;
            for &entry in &table.items {
                if n_rand >= acc && n_rand < acc + entry.rate {
                    chosen = Some(entry);
                    break;
                }
                acc = acc.saturating_add(entry.rate);
            }
            let entry = chosen?;

            // Mirror `KNpc::LoseSingleItem` level calculation, clamped >= 1 so Lv1 mobs drop Grade-1 gear
            let mut max_lv = (npc_level as i32 / table.max_item_level_scale)
                .clamp(table.min_item_level, table.max_item_level);
            let mut min_lv = (npc_level as i32 / table.min_item_level_scale)
                .clamp(table.min_item_level, table.max_item_level);
            if max_lv < min_lv {
                std::mem::swap(&mut min_lv, &mut max_lv);
            }
            let span = (max_lv - min_lv + 1).max(1) as u64;
            let item_level = min_lv + (splitmix(seed ^ 0x4C45_564C) % span) as i32;

            if entry.genre == ITEM_GENRE_MEDICINE {
                let med_lv = item_level.clamp(1, 5);
                return self.make_potion(uid, entry.detail.min(255) as u8, med_lv, 1);
            }
            if entry.genre == ITEM_GENRE_QUEST
                || entry.genre == ITEM_GENRE_TOWNPORTAL
                || entry.genre == ITEM_GENRE_MAGIC
            {
                let simple = self.find_simple_item(entry.genre, entry.detail, entry.particular)?;
                return Some(Self::stamped(self, ItemInstance {
                    uid,
                    name: simple.name.clone(),
                    genre: simple.genre,
                    count: 1,
                    detail: simple.detail,
                    particular: simple.particular,
                    series: 0,
                    level: item_level.max(1),
                    req_level: 1,
                    req_sex: None,
                    req_str: 0,
                    req_dex: 0,
                    req_vit: 0,
                    req_eng: 0,
                    req_series: None,
                    req_faction: None,
                    quality: 0,
                    price: simple.price,
                    icon: simple.icon.clone(),
                    obj_idx: simple.obj_idx,
                    min_dmg: 0,
                    max_dmg: 0,
                    defense: 0,
                    attack_rating_pct: 0,
                    durability: -1,
                    max_durability: 0,
                    width: simple.width,
                    height: simple.height,
                    grid_x: u8::MAX,
                    grid_y: u8::MAX,
                    grid_tab: 0,
                    gold_id: 0,
                    ma_levels: [0; 6],
                    gold_set_id: 0,
                    gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
                    magic: Vec::new(),
                    magic_times: Vec::new(),
                    forbit_sell: false,
                    stack: StackRule::NONE,
                }));
            }
            if entry.genre != ITEM_GENRE_EQUIP {
                return None;
            }
            let tpl = self.find_equip_template(entry.detail, entry.particular, item_level)?;
            (tpl, table.magic_rate.max(1) as u64)
        } else {
            if self.templates.is_empty() {
                return None;
            }
            let r0 = splitmix(seed ^ 0x4954_454D);
            if (r0 % 100) >= 65 {
                return None;
            }
            let max_lv = ((npc_level as i32 + 9) / 10).clamp(1, 5);
            let pool: Vec<&ItemTemplate> = self
                .templates
                .iter()
                .filter(|t| t.detail < 10 && t.level <= max_lv)
                .collect();
            let cand = if pool.is_empty() {
                self.templates.iter().filter(|t| t.detail < 10).collect()
            } else {
                pool
            };
            if cand.is_empty() {
                return None;
            }
            let r1 = splitmix(seed ^ 0x5049_434B);
            (cand[(r1 as usize) % cand.len()], 3u64)
        };

        // Verified against `jx_linux_y::gGenRandomItem` (`0x08094c40`):
        // inherit NPC `m_Series` when in 0..=4, else fall back to random 0..5.
        let series = npc_series
            .filter(|&s| s <= 4)
            .unwrap_or_else(|| (splitmix(seed ^ 0x5345_5249) % 5) as u8);
        let magic = self.roll_equip_magic(tpl, series, magic_rate, luck, seed);
        Some(Self::stamped(self, Self::build_equip_instance(tpl, series, magic, uid)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 6x10 armour piece that fills one whole bag page.
    fn page_item(uid: u32, tab: u8) -> ItemInstance {
        ItemInstance {
            uid,
            name: "page".into(),
            detail: 2,
            price: 1,
            width: BAG_GRID_W as u8,
            height: BAG_GRID_H as u8,
            grid_x: 0,
            grid_y: 0,
            grid_tab: tab,
            ..Default::default()
        }
    }

    #[test]
    fn sell_price_rounds_on_full_stack_353() {
        let mut it = ItemInstance { uid: 1, name: "test".into(), genre: 1, ..Default::default() };
        it.price = 0;
        it.count = 1;
        assert_eq!(it.sell_price(), 0);
        it.price = 3;
        it.count = 1;
        assert_eq!(it.sell_price(), 0);
        it.count = 10;
        assert_eq!(it.sell_price(), 7);
    }

    #[test]
    fn sell_price_for_qty_rounds_low_price_items_475() {
        let mut it = ItemInstance { uid: 1, name: "test".into(), genre: 1, ..Default::default() };
        it.count = 10;
        it.price = 1;
        assert_eq!(it.sell_price(), 2); // 10 / 4
        assert_eq!(it.sell_price_for_qty(1), 0);
        assert_eq!(it.sell_price_for_qty(3), 0);
        assert_eq!(it.sell_price_for_qty(4), 1);
        assert_eq!(it.sell_price_for_qty(7), 1);
        it.price = 3;
        assert_eq!(it.sell_price(), 7); // 30 / 4
        assert_eq!(it.sell_price_for_qty(1), 0);
        assert_eq!(it.sell_price_for_qty(2), 1);
        assert_eq!(it.sell_price_for_qty(3), 2);
        assert_eq!(it.sell_price_for_qty(10), 7);
        it.genre = ITEM_GENRE_QUEST;
        assert_eq!(it.sell_price_for_qty(10), 0);
        it.genre = ITEM_GENRE_EQUIP;
        it.quality = 2;
        it.forbit_sell = false;
        assert!(it.is_sellable(), "Hoàng Kim không bị chặn theo quality");
        it.forbit_sell = true;
        assert!(!it.is_sellable());
        assert_eq!(it.sell_price(), 0);
    }

    #[test]
    fn stack_rule_matches_kitem_is_same_for_stack_with_1003() {
        let mut a = ItemInstance {
            genre: ITEM_GENRE_MAGIC,
            detail: 1,
            particular: 196,
            level: 3,
            series: 1,
            stack: StackRule {
                max_stack: 50,
                cmp_level: true,
                cmp_series: false,
                cmp_magic_levels: [false; 6],
            },
            ..Default::default()
        };
        let mut b = a.clone();
        assert!(a.is_stackable());
        assert_eq!(a.max_stack(), 50);
        assert!(a.can_stack_with(&b));

        // Different level blocked when cmp_level == true.
        b.level = 4;
        assert!(!a.can_stack_with(&b));
        b.level = 3;

        // Different max_stack blocked (`KItemList::StackItem` nCount == iVar4).
        b.stack.max_stack = 100;
        assert!(!a.can_stack_with(&b));
        b.stack.max_stack = 50;

        // cmp_series blocks different series.
        a.stack.cmp_series = true;
        b.stack.cmp_series = true;
        b.series = 2;
        assert!(!a.can_stack_with(&b));
        b.series = 1;
        assert!(a.can_stack_with(&b));

        // Non-stackable (potions / townportal / bStack=0).
        let pot = ItemInstance {
            genre: ITEM_GENRE_MEDICINE,
            detail: 0,
            level: 1,
            stack: StackRule::NONE,
            ..Default::default()
        };
        assert!(!pot.is_stackable());
        assert_eq!(pot.max_stack(), 1);
        assert!(!pot.can_stack_with(&pot));
    }

    #[test]
    fn forbit_rule_matches_gold_by_record_index() {
        let rule = ForbitItemRule {
            genre: 0,
            detail: 430,
            detail2: 433,
            particular: 1,
            particular2: 0,
            quality: 1,
            level: -1,
            detail_range: true,
            particular_range: false,
            forbit_sell: true,
        };
        let mut gold = ItemInstance {
            genre: ITEM_GENRE_EQUIP,
            quality: 2,
            gold_id: 430,
            ..Default::default()
        };
        assert!(rule.matches(&gold));
        gold.gold_id = 429;
        assert!(!rule.matches(&gold));
        gold.gold_id = 430;
        gold.quality = 0;
        assert!(!rule.matches(&gold), "quality gốc 1 chỉ khớp Hoàng Kim");
    }

    #[test]
    fn bag_has_five_pages() {
        assert_eq!(BAG_TABS, 5);
    }

    #[test]
    fn new_item_goes_to_page_three_when_pages_one_and_two_are_full() {
        let bag = vec![page_item(1, 0), page_item(2, 1)];
        assert_eq!(grid_find_first_fit(&bag, BAG_TABS, None, BAG_GRID_W, BAG_GRID_H, 1, 1, None), Some((2, 0, 0)));
    }

    #[test]
    fn new_item_does_not_fit_when_all_five_pages_are_full() {
        let bag: Vec<_> = (0..5).map(|t| page_item(t as u32 + 1, t)).collect();
        assert_eq!(grid_find_first_fit(&bag, BAG_TABS, None, BAG_GRID_W, BAG_GRID_H, 1, 1, None), None);
    }

    /// An old save holds items on pages 0 and 1 only; they keep their places.
    #[test]
    fn old_save_items_keep_their_pages_and_cells() {
        let mut a = page_item(1, 1);
        a.width = 1;
        a.height = 1;
        a.grid_x = 4;
        a.grid_y = 7;
        let mut bag = vec![page_item(2, 0), a];
        grid_ensure_all_placed(&mut bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        assert_eq!((bag[0].grid_tab, bag[0].grid_x, bag[0].grid_y), (0, 0, 0));
        assert_eq!((bag[1].grid_tab, bag[1].grid_x, bag[1].grid_y), (1, 4, 7));
    }

    #[test]
    fn custom_blue_equip_enforces_parity_series_duplicates_and_clamp() {
        let mut drop_rates = [0i32; 10];
        drop_rates[0] = 100;
        let catalog = ItemCatalog {
            templates: vec![ItemTemplate {
                name: "Kiếm Thử".into(),
                detail: 0,
                particular: 1,
                level: 10,
                req_level: 10,
                width: 1,
                height: 3,
                req_series: Some(2),
                ..Default::default()
            }],
            magic_rows: vec![
                MagicAttrRow {
                    is_prefix: true,
                    series_req: None,
                    req_level: 10,
                    attr_id: 126,
                    min_val: 10,
                    max_val: 50,
                    min_val2: 0,
                    max_val2: 0,
                    min_val3: 0,
                    max_val3: 0,
                    drop_rates,
                },
                MagicAttrRow {
                    is_prefix: false,
                    series_req: Some(2),
                    req_level: 10,
                    attr_id: 101,
                    min_val: 5,
                    max_val: 25,
                    min_val2: 0,
                    max_val2: 0,
                    min_val3: 0,
                    max_val3: 0,
                    drop_rates,
                },
                MagicAttrRow {
                    is_prefix: false,
                    series_req: Some(3),
                    req_level: 10,
                    attr_id: 102,
                    min_val: 5,
                    max_val: 25,
                    min_val2: 0,
                    max_val2: 0,
                    min_val3: 0,
                    max_val3: 0,
                    drop_rates,
                },
            ],
            ..Default::default()
        };

        // Even slot = prefix only; odd slot = suffix matching series only.
        assert_eq!(
            catalog.valid_magic_rows_for_slot(0, 0, 2).iter().map(|r| r.attr_id).collect::<Vec<_>>(),
            vec![126]
        );
        assert_eq!(
            catalog.valid_magic_rows_for_slot(0, 1, 2).iter().map(|r| r.attr_id).collect::<Vec<_>>(),
            vec![101]
        );
        assert_eq!(
            catalog.valid_magic_rows_for_slot(0, 1, 3).iter().map(|r| r.attr_id).collect::<Vec<_>>(),
            vec![102]
        );

        // Fixed template series (2) wins over caller series (0); values are clamped.
        let built = catalog
            .build_custom_blue_equip(0, 1, 10, 0, &[(126, 10, 999), (101, 10, -5)], 77)
            .expect("valid custom blue equip");
        assert_eq!(built.quality, 1);
        assert_eq!(built.series, 2);
        assert_eq!(built.magic.len(), 2);
        assert_eq!((built.magic[0].attr_id, built.magic[0].val), (126, 50));
        assert_eq!((built.magic[1].attr_id, built.magic[1].val), (101, 5));

        // Wrong series suffix rejected.
        assert_eq!(
            catalog.build_custom_blue_equip(0, 1, 10, 2, &[(126, 10, 20), (102, 10, 10)], 78).unwrap_err(),
            "invalid_magic_line"
        );
        // Duplicate attr_id rejected.
        assert_eq!(
            catalog.build_custom_blue_equip(0, 1, 10, 2, &[(126, 10, 20), (101, 10, 10), (126, 10, 30)], 79).unwrap_err(),
            "duplicate_attr"
        );

        // Random max-option roll picks valid parity/series lines at max values.
        let rolled = catalog
            .roll_random_blue_max_6(0, 1, 10, 0, 80, 0x1234)
            .expect("random max blue equip");
        assert_eq!(rolled.quality, 1);
        assert_eq!(rolled.series, 2);
        assert_eq!(rolled.magic.len(), 2);
        assert_eq!((rolled.magic[0].attr_id, rolled.magic[0].val), (126, 50));
        assert_eq!((rolled.magic[1].attr_id, rolled.magic[1].val), (101, 25));
    }

}
