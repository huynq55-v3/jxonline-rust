use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, RwLock};

use crate::item::{ItemInstance, ITEM_GENRE_EQUIP, ITEM_GENRE_MAGIC};
use jx_combat::lookup::Lookup;
use crate::listen::{broadcast_global_news, push_to_world_others, save_account_snapshot, ActiveDialog, Role, World};
use crate::module::{Call, Choice, ModuleDialog, Modules, ServerModule};
use crate::player::faction_id_u8 as faction_id_from_str;

const ID: &str = "admin-card";
const DETAIL: u16 = 1;
const PARTICULAR: u16 = u16::MAX;
const PAGE_SIZE: usize = 4;

// The ten schools use the same order as GetLastFactionNumber and the VLOFFLINE skill tables.
const SECT_SKILLS: [(&[u16], Option<u16>); 10] = [
    (&[318, 319, 321], None),
    (&[322, 323, 325], None),
    (&[339, 342, 302, 351], None),
    (&[353, 355, 390], None),
    (&[328, 380, 332], None), // Nga My: SHXT không có kỹ năng 120.
    (&[336, 337], None), // Thúy Yên: SHXT không có kỹ năng 120.
    (&[357, 359], None),
    (&[361, 362, 391], None), // Thiên Nhẫn: SHXT không có kỹ năng 120.
    (&[365, 368], None), // Võ Đang: SHXT không có kỹ năng 120 (716).
    (&[372, 375, 394], None),
];

const SECT_BASIC_SKILLS: [&[u16]; 10] = [
    // shaolin
    &[14, 10, 8, 4, 6, 15, 16, 20, 271, 11, 19, 273, 21],
    // tianwang
    &[34, 30, 29, 26, 23, 24, 33, 37, 35, 31, 40, 42, 32, 36, 41, 324],
    // tangmen
    &[45, 43, 347, 303, 50, 54, 47, 343, 345, 349, 249, 48, 58, 341],
    // wudu
    &[63, 65, 62, 60, 67, 70, 66, 68, 384, 64, 69, 356, 73, 72, 71, 75, 74],
    // emei
    &[85, 80, 77, 79, 93, 385, 82, 89, 86, 92, 88, 252, 91, 282],
    // cuiyan
    &[99, 102, 95, 97, 269, 105, 113, 100, 109, 108, 114, 111],
    // gaibang
    &[122, 119, 116, 115, 129, 274, 124, 277, 128, 125, 130, 360],
    // tianren
    &[135, 145, 132, 131, 136, 137, 141, 138, 140, 364, 143, 142, 150, 148],
    // wudang
    &[153, 155, 152, 151, 159, 164, 158, 160, 157, 165, 166, 267],
    // kunlun
    &[169, 179, 167, 168, 392, 171, 174, 178, 172, 393, 173, 175, 181, 176, 90, 275, 182, 630],
];

const SERIES_NAMES: [&str; 5] = [
    "Hệ Kim (Thiếu Lâm / Thiên Vương)",
    "Hệ Mộc (Đường Môn / Ngũ Độc)",
    "Hệ Thủy (Nga Mi / Thúy Yên)",
    "Hệ Hỏa (Cái Bang / Thiên Nhẫn)",
    "Hệ Thổ (Võ Đang / Côn Lôn)",
];

const FACTIONS: [(u8, &str, i32, &str); 10] = [
    (0, "shaolin", 1, "Thiếu Lâm"),
    (0, "tianwang", 3, "Thiên Vương"),
    (1, "tangmen", 3, "Đường Môn"),
    (1, "wudu", 2, "Ngũ Độc"),
    (2, "emei", 1, "Nga Mi"),
    (2, "cuiyan", 3, "Thúy Yên"),
    (3, "gaibang", 1, "Cái Bang"),
    (3, "tianren", 2, "Thiên Nhẫn"),
    (4, "wudang", 1, "Võ Đang"),
    (4, "kunlun", 3, "Côn Lôn"),
];

const GOLD_SETS: [(&str, u16); 4] = [
    ("Định Quốc (5 món)", 33),
    ("Kim Phong", 36),
    ("Nhu Tình", 38),
    ("An Bang", 34),
];

const BLUE_SLOTS: [&str; 10] = [
    "Vũ khí cận chiến",
    "Ám khí",
    "Áo",
    "Nhẫn",
    "Dây chuyền",
    "Giày",
    "Thắt lưng",
    "Mũ",
    "Bao tay",
    "Ngọc bội",
];

/// The kinds of `BLUE_SLOTS` that `magicattriblevel.txt` has lines for.
const PURPLE_KINDS: [u8; 7] = [0, 1, 2, 5, 6, 7, 8];

const LEVELS: [i32; 8] = [60, 80, 90, 100, 120, 150, 180, 200];
const REPUTE_GAINS: [i32; 5] = [1, 10, 50, 100, 500];
const SILVER_PER_VAN: i64 = 10_000;
/// Most silver the card lets a character carry (200 000 vạn).
const MAX_CARRIED_SILVER: i64 = 2_000_000_000;

/// Cached `(template_id, vi_name, kind, series)` rows from `settings/NpcS.txt`.
struct NpcNameEntry {
    template_id: i32,
    name: String,
    folded: String,
    kind: i16,
    series: i32,
}

/// The card that gives an administrator items, levels and skills.
pub(crate) struct AdminCardModule {
    accounts: Mutex<HashSet<String>>,
    npc_names: RwLock<Vec<NpcNameEntry>>,
}

impl Default for AdminCardModule {
    fn default() -> Self {
        Self {
            accounts: Mutex::new(configured_accounts()),
            npc_names: RwLock::new(Vec::new()),
        }
    }
}

impl ServerModule for AdminCardModule {
    fn id(&self) -> &'static str {
        ID
    }

    fn commands(&self) -> &'static [&'static str] {
        &["dlg_number", "test_tool"]
    }

    /// `dlg_number <n>`: the number that the card asked for.
    /// `test_tool <action> [args...]`: direct command backend for `Công cụ thử` UI,
    /// gated by `JX_ADMIN_CARD_ACCOUNTS` (`is_admin`).
    fn command(&self, world: &World, call: &Call) -> String {
        if call.name == "test_tool" {
            return handle_test_tool(world, call);
        }
        let number = call.args.first().and_then(|v| v.parse::<i32>().ok());
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(record) = accounts.get_mut(call.account) else {
            return "fail enter first\n".to_string();
        };
        let active = record.active_session == Some(call.session);
        let Some(role) = record.role.as_mut() else {
            return "fail enter first\n".to_string();
        };
        let asked = matches!(&role.dialog, Some(ActiveDialog::Module(dialog)) if dialog.data.is::<NumberPrompt>());
        if !active || !asked {
            return "fail dlg_number\n".to_string();
        }
        let Some(ActiveDialog::Module(dialog)) = role.dialog.take() else {
            return "fail dlg_number\n".to_string();
        };
        let Ok(prompt) = dialog.data.downcast::<NumberPrompt>() else {
            return "fail dlg_number\n".to_string();
        };
        let (reply, changed) = answer_number(role, world, call.account, *prompt, number);
        drop(accounts);
        if changed {
            save_account_snapshot(world, call.account);
        }
        reply
    }

    fn on_enter(&self, world: &World, role: &mut Role, account: &str) -> bool {
        if matches!(&role.dialog, Some(ActiveDialog::Module(dialog)) if dialog.module == ID) {
            role.dialog = None;
        }
        if !role.is_simbot {
            let flag = u8::from(is_admin(&world.modules, account));
            role.pending_events.push(format!("admin_flag {flag}"));
        }
        // Replaced by the in-game `Công cụ thử` panel (`test_tool` command).
        // `issue()` remains available for explicit callers/tests.
        false
    }

    fn use_item(&self, world: &World, role: &mut Role, account: &str, item: &ItemInstance, active: bool) -> Option<String> {
        if !is_card(item) {
            return None;
        }
        Some(if active { open(role, world, account, item.uid) } else { "fail admin_card_denied\n".into() })
    }

    fn choose(&self, world: &World, choice: Choice) -> String {
        let Ok(dialog) = choice.data.downcast::<Dialog>() else {
            return "dlg_close\nok choose\n".to_string();
        };
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(choice.account).and_then(|a| a.role.as_mut()) else {
            return "fail enter first\n".to_string();
        };
        if !choice.active {
            role.dialog = Some(ActiveDialog::Module(ModuleDialog { module: ID, data: dialog }));
            return "dlg_close\nfail admin_card_denied\n".into();
        }
        let (reply, changed, global_news) = choose(role, world, choice.account, *dialog, choice.index);
        drop(accounts);
        if let Some(news) = global_news {
            broadcast_global_news(world, &news);
        }
        if changed {
            save_account_snapshot(world, choice.account);
        }
        reply
    }
}

/// True for an account that gets the card.
pub(crate) fn is_admin(modules: &Modules, account: &str) -> bool {
    modules
        .get::<AdminCardModule>()
        .is_some_and(|module| module.accounts.lock().expect("admins").contains(account))
}

#[cfg(test)]
pub(crate) fn set_admins(modules: &Modules, accounts: &[&str]) {
    *modules.get::<AdminCardModule>().unwrap().accounts.lock().unwrap() =
        accounts.iter().map(|name| name.to_string()).collect();
}

pub(crate) struct Dialog {
    pub card_uid: u32,
    options: Vec<(String, Action)>,
}

/// The card waits for the number of this reward. It is used up by the first answer.
pub(crate) struct NumberPrompt {
    card_uid: u32,
    points: Points,
}

/// Rewards whose amount the player types.
#[derive(Clone, Copy)]
enum Points {
    Skill,
    Attribute,
    Van,
    Lead,
}

impl Points {
    fn max(self) -> i32 {
        match self {
            Points::Skill | Points::Attribute | Points::Van => 100_000,
            Points::Lead => 1_000_000_000,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Points::Skill => "điểm kỹ năng",
            Points::Attribute => "điểm tiềm năng",
            Points::Van => "vạn lượng",
            Points::Lead => "kinh nghiệm lãnh đạo",
        }
    }
}

#[derive(Clone, Copy)]
enum BossTier {
    /// Boss Tiểu Hoàng Kim (`562..=568, 582, 583` from `data/server/script/missions/boss/make*.lua`;
    /// templates exist in `data/client/settings/npcs.txt`).
    Small,
    /// Boss Đại Hoàng Kim (`739..=748` from `data/client/script/missions/boss/callboss_incity.lua`).
    Big,
}

struct GoldBossSpec {
    template_id: i32,
    name: &'static str,
    level: i16,
    series_label: &'static str,
}

const SMALL_GOLD_BOSSES: &[GoldBossSpec] = &[
    GoldBossSpec { template_id: 562, name: "Đạo Thanh Chân Nhân", level: 95, series_label: "Thổ" },
    GoldBossSpec { template_id: 563, name: "Gia Luật Tị Ly", level: 95, series_label: "Hỏa" },
    GoldBossSpec { template_id: 564, name: "Hoàn Nhan Tuyết Y", level: 95, series_label: "Hỏa" },
    GoldBossSpec { template_id: 565, name: "Đoan Mộc Duệ", level: 95, series_label: "Hỏa" },
    GoldBossSpec { template_id: 566, name: "Cổ Bách", level: 95, series_label: "Kim" },
    GoldBossSpec { template_id: 567, name: "Chung Linh Tú", level: 95, series_label: "Thủy" },
    GoldBossSpec { template_id: 568, name: "Hà Linh Phiêu", level: 95, series_label: "Thủy" },
    GoldBossSpec { template_id: 582, name: "Lam Y Y", level: 95, series_label: "Mộc" },
    GoldBossSpec { template_id: 583, name: "Mạnh Thương Lương", level: 95, series_label: "Hỏa" },
];

const BIG_GOLD_BOSSES: &[GoldBossSpec] = &[
    GoldBossSpec { template_id: 739, name: "Vương Tá", level: 95, series_label: "Kim" },
    GoldBossSpec { template_id: 740, name: "Huyền Giác Đại Sư", level: 95, series_label: "Kim" },
    GoldBossSpec { template_id: 741, name: "Đường Bất Nhiễm", level: 95, series_label: "Mộc" },
    GoldBossSpec { template_id: 742, name: "Bạch Doanh Doanh", level: 95, series_label: "Mộc" },
    GoldBossSpec { template_id: 743, name: "Thanh Tuyệt Sư Thái", level: 95, series_label: "Thủy" },
    GoldBossSpec { template_id: 744, name: "Yên Hiểu Trái", level: 95, series_label: "Thủy" },
    GoldBossSpec { template_id: 745, name: "Hà Nhân Ngã", level: 95, series_label: "Hỏa" },
    GoldBossSpec { template_id: 746, name: "Đơn Tư Nam", level: 95, series_label: "Thổ" },
    GoldBossSpec { template_id: 747, name: "Tuyền Cơ Tử", level: 95, series_label: "Thổ" },
    GoldBossSpec { template_id: 748, name: "Hàn Mông", level: 95, series_label: "Kim" },
];

#[derive(Clone, Copy)]
enum Page {
    Main,
    Series,
    Faction(u8),
    Skills,
    SectGold,
    Gold,
    Horses(usize),
    Blue(usize),
    Purple { filled: bool },
    Ores,
    AttributeOres,
    Levels,
    Points,
    Repute,
    Lead,
    SmallGoldBoss,
    BigGoldBoss,
}

#[derive(Clone, Copy)]
enum Action {
    Open(Page),
    Close,
    SwitchFaction(usize),
    Learn { tier_120: bool, max: bool },
    UnlockAllSkills,
    ResetSkills,
    AddCash(i32),
    GiveShenXingFu,
    SpawnGoldBoss { tier: BossTier, template_id: Option<i32> },
    Gold(u16),
    SectGold(u16),
    Horse { particular: u16, level: i32 },
    Blue(u8),
    Purple { detail: u8, filled: bool },
    /// Three Huyền Tinh of one level.
    Stones(i32),
    /// One empty ore for each slot.
    EmptyOres,
    /// One level-10 ore for each slot, for one kind of item.
    AttributeOres(u8),
    SetLevel(i32),
    AddLevels(i32),
    Ask(Points),
    Give(Points, i32),
    Repute(i32),
}

fn configured_accounts() -> HashSet<String> {
    std::env::var("JX_ADMIN_CARD_ACCOUNTS")
        .unwrap_or_default()
        .split(',')
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

pub(crate) fn is_card(item: &ItemInstance) -> bool {
    item.genre == ITEM_GENRE_MAGIC && item.detail == DETAIL && item.particular == PARTICULAR
}

pub(crate) fn issue(role: &mut Role, world: &World, account: &str) -> bool {
    if !is_admin(&world.modules, account)
        || role
            .stats
            .bag
            .iter()
            .chain(&role.stats.store_box)
            .any(is_card)
    {
        return false;
    }
    let uid = next_uid(world);
    let card = world
        .item_catalog
        .make_lua_item(ITEM_GENRE_MAGIC, DETAIL, PARTICULAR, 1, 0, uid)
        .unwrap_or_else(|| ItemInstance {
            uid,
            name: "Thẻ Admin".into(),
            genre: ITEM_GENRE_MAGIC,
            count: 1,
            detail: DETAIL,
            particular: PARTICULAR,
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
            icon: r"\spr\item\questkey\obj_item_cardg.spr".into(),
            obj_idx: 41,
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
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            magic_times: Vec::new(),
            base_price: 0,
            magic: Vec::new(),
            ma_levels: [0; 6],
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
    match role.stats.add_to_bag(card) {
        Ok((tab, _, _)) => {
            role.pending_msgs.push(format!(
                "Đã nhận Thẻ Admin ở trang {} hành trang [I]. Nhấp chuột phải vào thẻ để mở menu.",
                tab + 1
            ));
            true
        }
        Err(_) => {
            role.pending_msgs
                .push("Hành trang không đủ chỗ nhận Thẻ Admin.".into());
            false
        }
    }
}

fn window<D: Send + 'static>(data: D) -> ActiveDialog {
    ActiveDialog::Module(ModuleDialog { module: ID, data: Box::new(data) })
}

fn next_uid(world: &World) -> u32 {
    world.next_uid.fetch_add(1, Ordering::Relaxed)
}

fn can_use(role: &Role, world: &World, account: &str, uid: u32) -> bool {
    is_admin(&world.modules, account)
        && !role.stats.is_dead()
        && role
            .stats
            .bag
            .iter()
            .any(|item| item.uid == uid && is_card(item))
}

fn open(role: &mut Role, world: &World, account: &str, uid: u32) -> String {
    if !can_use(role, world, account, uid) {
        return "fail admin_card_denied\n".into();
    }
    format!("{}ok useitem {uid}\n", render(role, world, uid, Page::Main))
}

fn paginated(
    page: usize,
    options: Vec<(String, Action)>,
    page_action: impl Fn(usize) -> Page,
) -> Vec<(String, Action)> {
    let has_next = (page + 1) * PAGE_SIZE < options.len();
    let mut current: Vec<_> = options
        .into_iter()
        .skip(page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .collect();
    if has_next {
        current.push(("Trang sau".into(), Action::Open(page_action(page + 1))));
    } else if page > 0 {
        current.push(("Trang đầu".into(), Action::Open(page_action(0))));
    }
    current
}

fn render(role: &mut Role, world: &World, uid: u32, page: Page) -> String {
    let mut out = String::from("dlg_text Thẻ Admin");
    let has_120 = faction_id_from_str(&role.stats.faction)
        .map(|faction| SECT_SKILLS[usize::from(faction)].1.is_some())
        .unwrap_or(true);
    let status;
    let (title, mut options): (&str, Vec<_>) = match page {
        Page::Levels => {
            status = format!("Chọn cấp (cấp hiện tại: {}). Hạ cấp sẽ đưa kỹ năng về 0 và trả lại điểm", role.stats.level);
            let mut options: Vec<_> =
                LEVELS.iter().map(|&level| (format!("Cấp {level}"), Action::SetLevel(level))).collect();
            options.extend([10, 1].map(|n| (format!("Tăng thêm {n} cấp"), Action::AddLevels(n))));
            (&status, options)
        }
        Page::Points => (
            "Chọn loại điểm",
            vec![
                ("Điểm kỹ năng".into(), Action::Ask(Points::Skill)),
                ("Điểm tiềm năng".into(), Action::Ask(Points::Attribute)),
                ("Tiền vạn".into(), Action::Ask(Points::Van)),
                ("Danh vọng".into(), Action::Open(Page::Repute)),
                ("Kinh nghiệm lãnh đạo".into(), Action::Open(Page::Lead)),
            ],
        ),
        Page::Repute => {
            status = format!("Danh vọng hiện tại: {}", role.stats.repute());
            (&status, REPUTE_GAINS.iter().map(|&n| (format!("Thêm {n} điểm"), Action::Repute(n))).collect())
        }
        Page::Lead => {
            status = format!("Lãnh đạo: cấp {}, kinh nghiệm {}", role.stats.lead_level, role.stats.lead_exp);
            (
                &status,
                vec![
                    ("Thêm 100 điểm".into(), Action::Give(Points::Lead, 100)),
                    ("Nhập số điểm".into(), Action::Ask(Points::Lead)),
                ],
            )
        }
        Page::Main => (
            "",
            vec![
                (
                    if has_120 { "Kỹ năng 90 và 120" } else { "Kỹ năng 90" }.into(),
                    Action::Open(Page::Skills),
                ),
                ("Hoàng Kim môn phái".into(), Action::Open(Page::SectGold)),
                ("Bộ trang bị Hoàng Kim".into(), Action::Open(Page::Gold)),
                ("Ngựa yêu cầu cấp 80 trở lên".into(), Action::Open(Page::Horses(0))),
                ("Trang bị xanh ngẫu nhiên".into(), Action::Open(Page::Blue(0))),
                ("Trang bị tím ngẫu nhiên".into(), Action::Open(Page::Purple { filled: true })),
                ("Trang bị tím 6 ô trống".into(), Action::Open(Page::Purple { filled: false })),
                ("Huyền Tinh và khoáng thạch".into(), Action::Open(Page::Ores)),
                ("Chọn cấp".into(), Action::Open(Page::Levels)),
                ("Nhận điểm".into(), Action::Open(Page::Points)),
                ("Đổi hệ & Môn phái".into(), Action::Open(Page::Series)),
                ("Mở khóa toàn bộ kỹ năng".into(), Action::UnlockAllSkills),
                ("Reset kỹ năng".into(), Action::ResetSkills),
                ("Tặng 10 vạn lượng".into(), Action::AddCash(100_000)),
                ("Nhận Thần Hành Phù".into(), Action::GiveShenXingFu),
                ("Triệu hồi Boss Tiểu Hoàng Kim".into(), Action::Open(Page::SmallGoldBoss)),
                ("Triệu hồi Boss Đại Hoàng Kim".into(), Action::Open(Page::BigGoldBoss)),
            ],
        ),
        Page::SmallGoldBoss => {
            let mut opts = vec![(
                "Ngẫu nhiên (Tiểu Hoàng Kim)".into(),
                Action::SpawnGoldBoss { tier: BossTier::Small, template_id: None },
            )];
            for b in SMALL_GOLD_BOSSES {
                opts.push((
                    format!("{} ({}, cấp {})", b.name, b.series_label, b.level),
                    Action::SpawnGoldBoss {
                        tier: BossTier::Small,
                        template_id: Some(b.template_id),
                    },
                ));
            }
            ("Chọn Boss Tiểu Hoàng Kim để triệu hồi", opts)
        }
        Page::BigGoldBoss => {
            let mut opts = vec![(
                "Ngẫu nhiên (Đại Hoàng Kim)".into(),
                Action::SpawnGoldBoss { tier: BossTier::Big, template_id: None },
            )];
            for b in BIG_GOLD_BOSSES {
                opts.push((
                    format!("{} ({}, cấp {})", b.name, b.series_label, b.level),
                    Action::SpawnGoldBoss {
                        tier: BossTier::Big,
                        template_id: Some(b.template_id),
                    },
                ));
            }
            ("Chọn Boss Đại Hoàng Kim để triệu hồi", opts)
        }
        Page::Series => (
            "Chọn ngũ hành muốn chuyển sang (sẽ tẩy điểm kỹ năng)",
            SERIES_NAMES
                .iter()
                .enumerate()
                .map(|(series, name)| ((*name).into(), Action::Open(Page::Faction(series as u8))))
                .collect(),
        ),
        Page::Faction(series) => (
            "Chọn môn phái",
            FACTIONS
                .iter()
                .enumerate()
                .filter(|(_, (s, _, _, _))| *s == series)
                .map(|(idx, (_, _, _, name))| ((*name).into(), Action::SwitchFaction(idx)))
                .collect(),
        ),
        Page::Skills => {
            let mut options = vec![
                (
                    "Kỹ năng 90 — cấp 1".into(),
                    Action::Learn {
                        tier_120: false,
                        max: false,
                    },
                ),
                (
                    "Kỹ năng 90 — cấp tối đa".into(),
                    Action::Learn {
                        tier_120: false,
                        max: true,
                    },
                ),
            ];
            if has_120 {
                options.extend([
                    (
                        "Kỹ năng 120 — cấp 1".into(),
                        Action::Learn {
                            tier_120: true,
                            max: false,
                        },
                    ),
                    (
                        "Kỹ năng 120 — cấp tối đa".into(),
                        Action::Learn {
                            tier_120: true,
                            max: true,
                        },
                    ),
                ]);
            }
            ("Kỹ năng của môn phái hiện tại", options)
        }
        Page::SectGold => {
            let mut sets = Vec::new();
            if let Some(faction) = faction_id_from_str(&role.stats.faction) {
                for item in world
                    .item_catalog
                    .gold_equips
                    .iter()
                    .filter(|item| item.req_faction == Some(faction))
                {
                    if !sets.iter().any(
                        |(_, action)| matches!(action, Action::SectGold(id) if *id == item.set_id),
                    ) {
                        let name = item
                            .name
                            .split_whitespace()
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" ");
                        sets.push((name, Action::SectGold(item.set_id)));
                    }
                }
            }
            let title = if sets.is_empty() {
                "Hãy gia nhập môn phái để nhận bộ Hoàng Kim"
            } else {
                "Chọn bộ Hoàng Kim của môn phái hiện tại"
            };
            (title, sets)
        }
        Page::Gold => (
            "Chọn bộ trang bị",
            GOLD_SETS
                .iter()
                .map(|&(name, set_id)| (name.into(), Action::Gold(set_id)))
                .collect(),
        ),
        Page::Horses(page) => {
            let mut horses: Vec<_> = world
                .item_catalog
                .templates
                .iter()
                .filter(|tpl| tpl.detail == 10 && tpl.req_level >= 80)
                .collect();
            horses.sort_by_key(|tpl| (tpl.req_level, tpl.particular, tpl.level));
            let options = horses
                .into_iter()
                .map(|tpl| {
                    (
                        format!("{} (bậc {}, cấp {})", tpl.name, tpl.level, tpl.req_level),
                        Action::Horse {
                            particular: u16::from(tpl.particular),
                            level: tpl.level,
                        },
                    )
                })
                .collect();
            ("Chọn ngựa", paginated(page, options, Page::Horses))
        }
        Page::Blue(page) => {
            let options = BLUE_SLOTS
                .iter()
                .enumerate()
                .map(|(detail, name)| ((*name).into(), Action::Blue(detail as u8)))
                .collect();
            (
                "Chọn loại trang bị xanh",
                paginated(page, options, Page::Blue),
            )
        }
        Page::Ores => (
            "Chọn nguyên liệu khảm nạm (khoáng thạch theo hệ nhân vật)",
            (1..=10)
                .map(|lv| (format!("3 Huyền Tinh cấp {lv}"), Action::Stones(lv)))
                .chain([
                    ("6 khoáng thạch trống".into(), Action::EmptyOres),
                    ("Khoáng thạch có thuộc tính cấp 10".into(), Action::Open(Page::AttributeOres)),
                ])
                .collect(),
        ),
        Page::AttributeOres => (
            "Chọn loại trang bị sẽ khảm",
            PURPLE_KINDS.map(|detail| (BLUE_SLOTS[detail as usize].into(), Action::AttributeOres(detail))).into(),
        ),
        Page::Purple { filled } => (
            if filled { "Chọn loại trang bị tím" } else { "Chọn loại trang bị tím 6 ô trống" },
            PURPLE_KINDS
                .iter()
                .map(|&detail| (BLUE_SLOTS[detail as usize].into(), Action::Purple { detail, filled }))
                .collect(),
        ),
    };
    if !matches!(page, Page::Main) {
        out.push_str("\\n");
        out.push_str(title);
        options.push(("Quay lại".into(), Action::Open(Page::Main)));
    }
    // The client ignores Esc in a dialog, so every page needs a choice that only closes it.
    options.push(("Thoát".into(), Action::Close));
    out.push('\n');
    for (idx, (label, _)) in options.iter().enumerate() {
        out.push_str(&format!("dlg_opt {idx} {label}\n"));
    }
    out.push_str("dlg_end\n");
    role.dialog = Some(window(Dialog {
        card_uid: uid,
        options,
    }));
    out
}

fn choose(
    role: &mut Role,
    world: &World,
    account: &str,
    dialog: Dialog,
    index: usize,
) -> (String, bool, Option<String>) {
    let uid = dialog.card_uid;
    if !can_use(role, world, account, uid) {
        return ("dlg_close\nfail admin_card_denied\n".into(), false, None);
    }
    let Some((_, action)) = dialog.options.get(index) else {
        return ("dlg_close\nok choose\n".into(), false, None);
    };
    let mut global_news = None;
    let (mut out, changed) = match *action {
        Action::Open(page) => (render(role, world, uid, page), false),
        Action::Close => ("dlg_close\n".into(), false),
        Action::SwitchFaction(idx) => switch_faction(role, world, idx),
        Action::Learn { tier_120, max } => learn(role, world, tier_120, max),
        Action::UnlockAllSkills => unlock_all_skills(role, world),
        Action::ResetSkills => reset_skills(role, world),
        Action::AddCash(amount) => {
            role.stats.cash = role.stats.cash.saturating_add(amount).max(0);
            (
                format!(
                    "dlg_close\nmsg Đã nhận {} lượng.\n{}",
                    amount,
                    role.stats.stat_line(&world.player_tables)
                ),
                true,
            )
        }
        Action::GiveShenXingFu => {
            let item_uid = next_uid(world);
            let Some(item) = world.item_catalog.make_lua_item(ITEM_GENRE_MAGIC, 1, 1266, 1, 0, item_uid) else {
                return ("dlg_close\nmsg Không tìm thấy Thần Hành Phù (6, 1, 1266) trong 004/magicscript.txt.\n".into(), false, None);
            };
            match role.stats.add_to_bag(item) {
                Ok((tab, _, _)) => (
                    format!(
                        "dlg_close\nmsg Đã nhận Thần Hành Phù ở trang {} hành trang [I]. Nhấp chuột phải để sử dụng.\n{}",
                        tab + 1,
                        role.stats.inv_lines()
                    ),
                    true,
                ),
                Err(_) => ("dlg_close\nmsg Hành trang không đủ chỗ trống!\n".into(), false),
            }
        }
        Action::SpawnGoldBoss { tier, template_id } => {
            let (msg, changed, news) = spawn_gold_boss(role, world, tier, template_id);
            global_news = news;
            (msg, changed)
        }
        Action::SetLevel(level) => set_level(role, world, level),
        Action::AddLevels(n) => set_level(role, world, role.stats.level + n),
        Action::Repute(n) => {
            role.stats.add_repute(n);
            received(role, world, n, "điểm danh vọng")
        }
        Action::Give(points, n) => give(role, world, points, n),
        Action::Ask(points) => {
            role.dialog = Some(window(NumberPrompt { card_uid: uid, points }));
            let (max, name) = (points.max(), points.name());
            (format!("dlg_close\nmsg Nhập số {name} muốn nhận (1 - {max}).\nnum_input {max}\n"), false)
        }
        action => grant(role, world, action),
    };
    out.push_str("ok choose\n");
    (out, changed, global_news)
}

/// The typed number for `prompt`. The caller has taken the prompt, so an answer sent twice
/// gives nothing.
fn answer_number(
    role: &mut Role,
    world: &World,
    account: &str,
    prompt: NumberPrompt,
    number: Option<i32>,
) -> (String, bool) {
    if !can_use(role, world, account, prompt.card_uid) {
        return ("dlg_close\nfail admin_card_denied\n".into(), false);
    }
    let max = prompt.points.max();
    let Some(n) = number.filter(|n| (1..=max).contains(n)) else {
        return (format!("msg Hãy nhập số nguyên từ 1 đến {max}.\nfail dlg_number\n"), false);
    };
    let (mut out, changed) = give(role, world, prompt.points, n);
    out.push_str("ok dlg_number\n");
    (out, changed)
}

fn give(role: &mut Role, world: &World, points: Points, n: i32) -> (String, bool) {
    let stats = &mut role.stats;
    match points {
        Points::Skill => stats.skill_points = stats.skill_points.saturating_add(n),
        Points::Attribute => stats.attr_points = stats.attr_points.saturating_add(n),
        Points::Van => {
            let silver = i64::from(stats.cash) + i64::from(n) * SILVER_PER_VAN;
            if silver > MAX_CARRIED_SILVER {
                return ("dlg_close\nmsg Vượt quá số tiền mang theo (200000 vạn). Hãy cất bớt vào rương.\n".into(), false);
            }
            stats.cash = silver as i32;
        }
        Points::Lead => {
            if !stats.add_lead_exp(i64::from(n), &world.player_tables) {
                return ("dlg_close\nmsg Lãnh đạo đã đạt cấp tối đa.\n".into(), false);
            }
        }
    }
    received(role, world, n, points.name())
}

fn received(role: &Role, world: &World, n: i32, what: &str) -> (String, bool) {
    let tables = &world.player_tables;
    let (stat, lead) = (role.stats.stat_line(tables), role.stats.lead_line(tables));
    (format!("dlg_close\nmsg Đã nhận {n} {what}.\n{stat}{lead}"), true)
}

fn set_level(role: &mut Role, world: &World, level: i32) -> (String, bool) {
    let before = role.stats.level;
    let tables = &world.player_tables;
    if !role.stats.set_level(level, tables) {
        return (format!("dlg_close\nmsg Nhân vật đang ở cấp {before}.\n"), false);
    }
    let now = role.stats.level;
    let mut out = format!("dlg_close\nmsg Nhân vật đã chuyển sang cấp {now}.\n");
    if now < before {
        out.push_str("msg Hạ cấp: kỹ năng thường đã về 0 (giữ nguyên kỹ năng 9x/vũ khí), hãy cộng lại điểm.\n");
    }
    out.push_str(&role.stats.stat_line(tables));
    out.push_str(&role.stats.skill_lines(tables));
    out.push_str("skills_end\n");
    (out, true)
}

/// Give a new simbot of a high level the faction and the skills that a player has at that level.
#[cfg(feature = "simbot")]
pub(crate) fn join_faction(role: &mut Role, world: &World, faction_idx: usize) {
    switch_faction(role, world, faction_idx);
    if role.stats.level >= 90 {
        learn(role, world, false, false);
    }
}

/// Five-element series of a faction.
#[cfg(feature = "simbot")]
pub(crate) fn faction_series(faction_idx: usize) -> Option<u8> {
    FACTIONS.get(faction_idx).map(|f| f.0)
}

fn switch_faction(role: &mut Role, world: &World, faction_idx: usize) -> (String, bool) {
    switch_faction_inner(role, world, faction_idx, true)
}

fn clear_all_effects(role: &mut Role) {
    role.active_aura = None;
    role.stats.skill_states.clear();
    role.stats.aura_bonuses.clear();
    role.stats.passive_bonuses.clear();
    role.stats.life_replenish = Default::default();
    role.stats.life_potion = Default::default();
    role.stats.mana_potion = Default::default();
    role.stats.stamina_potion = Default::default();
    role.status = crate::combat::CombatStatus::default();
    role.stat_dirty = true;
}

fn switch_faction_inner(
    role: &mut Role,
    world: &World,
    faction_idx: usize,
    add_basic_skills: bool,
) -> (String, bool) {
    let Some(&(series, faction, camp, label)) = FACTIONS.get(faction_idx) else {
        return ("dlg_close\nmsg Môn phái không hợp lệ.\n".into(), false);
    };
    let mut refunded: i32 = 0;
    role.stats.skills.retain(|s| {
        if matches!(s.id, 1 | 2 | 53 | 210 | 400) {
            true
        } else {
            refunded = refunded.saturating_add(s.level.max(0));
            false
        }
    });
    role.stats.skill_points = role.stats.skill_points.saturating_add(refunded).max(0);
    role.stats.series = series;
    role.stats.faction = faction.to_string();
    role.stats.last_faction = faction_idx as i32;
    role.stats.camp = camp;
    role.stats.cur_camp = camp;
    clear_all_effects(role);
    if add_basic_skills {
        for &skill_id in SECT_BASIC_SKILLS[faction_idx] {
            if role.stats.have_magic(skill_id) < 0 {
                role.stats.learn_magic(skill_id, 0);
            }
        }
    }
    role.stats.recalc_equip_bonuses(&world.player_tables);
    role.stats.life = role.stats.life.min(role.stats.life_max);
    role.stats.mana = role.stats.mana.min(role.stats.mana_max);
    role.stats.stamina = role.stats.stamina.min(role.stats.stamina_max);
    let mut out = String::from("dlg_close\n");
    out.push_str(&format!(
        "msg Đã chuyển sang {label} (đã xóa mọi buff/vòng sáng/thuốc). Hoàn lại {refunded} điểm kỹ năng.\n"
    ));
    out.push_str(&role.stats.stat_line(&world.player_tables));
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    out.push_str("skills_end\n");
    (out, true)
}

fn reset_to_white(role: &mut Role, world: &World) -> (String, bool) {
    let mut refunded: i32 = 0;
    role.stats.skills.retain(|s| {
        if matches!(s.id, 1 | 2 | 53 | 210 | 400) {
            true
        } else {
            refunded = refunded.saturating_add(s.level.max(0));
            false
        }
    });
    role.stats.skill_points = role.stats.skill_points.saturating_add(refunded).max(0);
    role.stats.faction.clear();
    role.stats.last_faction = -1;
    role.stats.camp = 0;
    role.stats.cur_camp = 0;
    clear_all_effects(role);
    role.stats.recalc_equip_bonuses(&world.player_tables);
    role.stats.life = role.stats.life.min(role.stats.life_max);
    role.stats.mana = role.stats.mana.min(role.stats.mana_max);
    role.stats.stamina = role.stats.stamina.min(role.stats.stamina_max);
    let mut out = format!(
        "msg Đã reset về chữ trắng (Vô Môn Phái, đã xóa mọi buff/vòng sáng/thuốc). Hoàn lại {refunded} điểm kỹ năng.\n"
    );
    out.push_str(&role.stats.stat_line(&world.player_tables));
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    out.push_str("skills_end\n");
    (out, true)
}

fn spawn_gold_boss(
    role: &Role,
    world: &World,
    tier: BossTier,
    template_id: Option<i32>,
) -> (String, bool, Option<String>) {
    let (list, elite, tier_label) = match tier {
        BossTier::Small => (SMALL_GOLD_BOSSES, 1u8, "Tiểu Hoàng Kim"),
        BossTier::Big => (BIG_GOLD_BOSSES, 2u8, "Đại Hoàng Kim"),
    };
    let now = world.frames.load(Ordering::Relaxed);
    let new_id = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1)
    };
    let spec = match template_id {
        Some(tid) => list.iter().find(|b| b.template_id == tid),
        None => list.get((now as usize + new_id as usize) % list.len()),
    };
    let Some(spec) = spec else {
        return (
            "dlg_close\nmsg Không tìm thấy cấu hình Boss Hoàng Kim.\n".into(),
            false,
            None,
        );
    };
    let boss_opt = {
        let root = world.root.lock().expect("root");
        crate::combat::build_npc_from_template(
            &root,
            &world.npc_templates,
            new_id,
            role.world,
            spec.template_id,
            spec.level,
            role.x + 96,
            role.y,
            spec.name.to_string(),
            elite,
        )
    };
    let Some(boss) = boss_opt else {
        return (
            format!(
                "dlg_close\nmsg Thiếu mẫu NPC {} ({}) trong settings/NpcS.txt.\n",
                spec.name, spec.template_id
            ),
            false,
            None,
        );
    };
    let boss_world = boss.world;
    let boss_name = boss.name.clone();
    let msg = format!(
        "dlg_close\nmsg Đã triệu hồi {} {} (ID {}, cấp {}, HP {}).\n",
        tier_label, boss.name, boss.template, boss.level, boss.hp_max
    );
    world.npcs.lock().expect("npcs").push(boss);
    // Return global news to broadcast after caller drops `world.accounts`.
    let news = crate::listen::boss_spawn_news_msg(world, boss_world, &boss_name);
    (msg, false, Some(news))
}

fn unlock_all_skills(role: &mut Role, world: &World) -> (String, bool) {
    let Some(faction) = faction_id_from_str(&role.stats.faction) else {
        return (
            "dlg_close\nmsg Hãy gia nhập môn phái trước khi mở khóa kỹ năng.\n".into(),
            false,
        );
    };
    let fidx = usize::from(faction);
    let (ids_90, id_120) = SECT_SKILLS[fidx];
    let mut changed = 0;
    for &id in SECT_BASIC_SKILLS[fidx]
        .iter()
        .chain(ids_90.iter())
        .chain(id_120.iter())
    {
        if world.player_tables.skill_def(id).is_some() && role.stats.have_magic(id) < 1 {
            role.stats.learn_magic(id, 1);
            changed += 1;
        }
    }
    let mut out = String::from("dlg_close\n");
    if changed > 0 {
        out.push_str(&format!("msg Đã mở khóa {changed} kỹ năng môn phái (cấp 1).\n"));
        out.push_str(&role.stats.skill_lines(&world.player_tables));
    } else {
        out.push_str("msg Toàn bộ kỹ năng môn phái đã được mở khóa.\n");
    }
    (out, changed > 0)
}

fn reset_skills(role: &mut Role, world: &World) -> (String, bool) {
    let mut refunded: i32 = 0;
    for s in &mut role.stats.skills {
        if !matches!(s.id, 1 | 2 | 53 | 210 | 400) {
            refunded = refunded.saturating_add(s.level.max(0));
            s.level = 0;
        }
    }
    role.stats.skill_points = role.stats.skill_points.saturating_add(refunded).max(0);
    role.stats.recalc_equip_bonuses(&world.player_tables);
    let mut out = String::from("dlg_close\n");
    out.push_str(&format!(
        "msg Đã reset kỹ năng và hoàn lại {refunded} điểm kỹ năng.\n"
    ));
    out.push_str(&role.stats.stat_line(&world.player_tables));
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    (out, true)
}

fn learn(role: &mut Role, world: &World, tier_120: bool, max: bool) -> (String, bool) {
    let Some(faction) = faction_id_from_str(&role.stats.faction) else {
        return (
            "dlg_close\nmsg Hãy gia nhập môn phái trước khi nhận kỹ năng.\n".into(),
            false,
        );
    };
    let (ids_90, id_120) = SECT_SKILLS[usize::from(faction)];
    let ids = if tier_120 {
        let Some(id) = id_120.as_ref() else {
            return (
                "dlg_close\nmsg Môn phái này chỉ mở kỹ năng đến cấp 90 trong SHXT.\n".into(),
                false,
            );
        };
        std::slice::from_ref(id)
    } else {
        ids_90
    };
    let Some(levels) = ids
        .iter()
        .map(|&id| {
            let def = world.player_tables.skill_def(id)?;
            Some((id, if max { def.max_level.clamp(1, 63) } else { 1 }))
        })
        .collect::<Option<Vec<_>>>()
    else {
        return (
            "dlg_close\nmsg Thiếu dữ liệu kỹ năng của môn phái.\n".into(),
            false,
        );
    };
    let mut changed = 0;
    for (id, level) in levels {
        if role.stats.have_magic(id) < level {
            role.stats.learn_magic(id, level);
            changed += 1;
        }
    }
    let mut out = String::from("dlg_close\n");
    if changed > 0 {
        out.push_str(&format!("msg Đã cấp hoặc nâng cấp {changed} kỹ năng.\n"));
        out.push_str(&role.stats.skill_lines(&world.player_tables));
        out.push_str("skills_end\n");
    } else {
        out.push_str("msg Các kỹ năng đã đạt cấp đã chọn.\n");
    }
    (out, changed > 0)
}

fn grant(role: &mut Role, world: &World, action: Action) -> (String, bool) {
    let catalog = &world.item_catalog;
    let items = match action {
        Action::Gold(_) | Action::SectGold(_) => {
            let faction = faction_id_from_str(&role.stats.faction);
            catalog
                .gold_equips
                .iter()
                .filter(|tpl| match action {
                    Action::Gold(id) => tpl.set_id == id,
                    Action::SectGold(id) => {
                        faction.is_some() && tpl.req_faction == faction && tpl.set_id == id
                    }
                    _ => unreachable!(),
                })
                .map(|tpl| {
                    let uid = next_uid(world);
                    catalog.make_gold_equip_by_id(i32::from(tpl.gold_id), uid, u64::from(uid))
                })
                .collect::<Option<Vec<_>>>()
        }
        Action::Horse { particular, level } => catalog
            .make_lua_item(ITEM_GENRE_EQUIP, 10, particular, level, 0, next_uid(world))
            .filter(|horse| horse.req_level >= 80)
            .map(|horse| vec![horse]),
        Action::Blue(detail) => catalog
            .roll_random_blue(detail, 10, role.stats.series, next_uid(world))
            .map(|item| vec![item]),
        Action::Purple { detail, filled } => catalog
            .roll_random_purple(detail, 10, role.stats.series, filled, next_uid(world))
            .map(|item| vec![item]),
        Action::Stones(level) => {
            (0..3).map(|_| catalog.make_ore(1, 147, level, 0, 0, next_uid(world))).collect()
        }
        Action::EmptyOres => {
            (149..=154).map(|kind| catalog.make_ore(1, kind, 1, role.stats.series, 0, next_uid(world))).collect()
        }
        Action::AttributeOres(detail) => {
            Some(catalog.roll_matching_ores(detail, 10, role.stats.series, 200, || next_uid(world)))
        }
        _ => unreachable!(),
    };
    let Some(items) = items.filter(|items| !items.is_empty()) else {
        return ("dlg_close\nmsg Thiếu dữ liệu trang bị.\n".into(), false);
    };
    let count = items.len();
    let what = if items[0].is_ore() { "nguyên liệu" } else { "trang bị" };
    // Stage placement so an interrupted grant or a full bag cannot leave part of a set behind.
    let mut staged = role.stats.clone();
    for item in items {
        if staged.add_to_bag(item).is_err() {
            return (
                "dlg_close\nmsg Hành trang không đủ chỗ nhận toàn bộ trang bị.\n".into(),
                false,
            );
        }
    }
    role.stats.bag = staged.bag;
    (
        format!(
            "dlg_close\nmsg Đã nhận {count} {what}.\n{}",
            role.stats.inv_lines()
        ),
        true,
    )
}

fn test_tool_flags_line(role: &Role, world: &World) -> String {
    let no_spawn = world
        .no_spawn_worlds
        .lock()
        .expect("no_spawn_worlds")
        .contains(&role.world);
    format!(
        "tt_flags {} {} {} {} {}\n",
        u8::from(role.dev_flags.god),
        u8::from(role.dev_flags.one_hit),
        u8::from(role.dev_flags.no_mana),
        u8::from(role.dev_flags.no_cd),
        u8::from(no_spawn),
    )
}

fn add_exp_with_levelup(role: &mut Role, world: &World, mut amount: i64) -> i32 {
    let mut levels_gained = 0;
    while amount > 0 && role.stats.level < 200 {
        let need = (role.stats.next_exp.max(1) as i64 - role.stats.exp as i64).max(1);
        if amount >= need {
            let step = need.min(i32::MAX as i64) as i32;
            levels_gained += role.stats.add_exp(step, &world.player_tables);
            amount -= need;
        } else {
            let step = amount.min(i32::MAX as i64) as i32;
            levels_gained += role.stats.add_exp(step, &world.player_tables);
            break;
        }
    }
    levels_gained
}

fn learn_basic_skills(role: &mut Role, world: &World) -> (String, bool) {
    let Some(faction) = faction_id_from_str(&role.stats.faction) else {
        return ("msg Hãy chọn môn phái trước khi học chiêu.\n".into(), false);
    };
    let fidx = usize::from(faction);
    let mut changed = 0;
    for &id in SECT_BASIC_SKILLS[fidx] {
        if world.player_tables.skill_def(id).is_some() && role.stats.have_magic(id) < 1 {
            role.stats.learn_magic(id, 1);
            changed += 1;
        }
    }
    let mut out = if changed > 0 {
        format!("msg Đã học {changed} kỹ năng 10x–6x (cấp 1).\n")
    } else {
        "msg Đã học đủ kỹ năng 10x–6x của môn phái.\n".to_string()
    };
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    out.push_str("skills_end\n");
    (out, changed > 0)
}

fn max_all_shxt_skills(role: &mut Role, world: &World) -> (String, bool) {
    let Some(faction) = faction_id_from_str(&role.stats.faction) else {
        return ("msg Hãy chọn môn phái trước khi nâng tối đa kỹ năng.\n".into(), false);
    };
    let fidx = usize::from(faction);
    let (ids_90, _) = SECT_SKILLS[fidx];
    let mut changed = 0;
    // SHXT scope: strictly basic (10x-6x) + 90 skills. Never 120/150.
    for &id in SECT_BASIC_SKILLS[fidx].iter().chain(ids_90.iter()) {
        let Some(def) = world.player_tables.skill_def(id) else {
            continue;
        };
        let target_lv = def.max_level.clamp(1, 63);
        if role.stats.have_magic(id) < target_lv {
            role.stats.learn_magic(id, target_lv);
            changed += 1;
        }
    }
    role.stats.recalc_equip_bonuses(&world.player_tables);
    let mut out = if changed > 0 {
        format!("msg Đã nâng tối đa {changed} kỹ năng (chuẩn SHXT).\n")
    } else {
        "msg Tất cả kỹ năng đã đạt cấp tối đa.\n".to_string()
    };
    out.push_str(&role.stats.stat_line(&world.player_tables));
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    out.push_str("skills_end\n");
    (out, changed > 0)
}

fn remove_90_skills(role: &mut Role, world: &World) -> (String, bool) {
    let Some(faction) = faction_id_from_str(&role.stats.faction) else {
        return ("msg Chưa gia nhập môn phái.\n".into(), false);
    };
    let (ids_90, _) = SECT_SKILLS[usize::from(faction)];
    let mut refunded = 0i32;
    let before = role.stats.skills.len();
    role.stats.skills.retain(|s| {
        if ids_90.contains(&s.id) {
            refunded = refunded.saturating_add(s.level.max(0));
            false
        } else {
            true
        }
    });
    let removed = before.saturating_sub(role.stats.skills.len());
    if role
        .active_aura
        .is_some_and(|(sid, _)| ids_90.contains(&sid))
    {
        role.active_aura = None;
    }
    role.stats.skill_points = role.stats.skill_points.saturating_add(refunded).max(0);
    role.stats.recalc_equip_bonuses(&world.player_tables);
    let mut out = if removed > 0 {
        format!("msg Đã xóa {removed} chiêu 90 (hoàn lại {refunded} điểm kỹ năng).\n")
    } else {
        "msg Nhân vật chưa có chiêu 90 nào.\n".to_string()
    };
    out.push_str(&role.stats.stat_line(&world.player_tables));
    out.push_str(&role.stats.skill_lines(&world.player_tables));
    out.push_str("skills_end\n");
    (out, removed > 0)
}

/// Direct command endpoint for the in-game `Công cụ thử` panel.
/// Gated by `JX_ADMIN_CARD_ACCOUNTS` (`is_admin`) and SHXT-capped at skill 90.
fn handle_test_tool(world: &World, call: &Call) -> String {
    if !is_admin(&world.modules, call.account) {
        return "fail admin_card_denied\n".to_string();
    }
    let Some(action) = call.args.first().copied() else {
        return "fail test_tool_usage\n".to_string();
    };
    let arg_i32 = |idx: usize| call.args.get(idx).and_then(|v| v.parse::<i32>().ok());
    let arg_i64 = |idx: usize| call.args.get(idx).and_then(|v| v.parse::<i64>().ok());
    let arg_usize = |idx: usize| call.args.get(idx).and_then(|v| v.parse::<usize>().ok());

    // Handle map-filler bot commands before locking `world.accounts` so lock order
    // (`map_filler` -> `accounts`) is always preserved.
    #[cfg(feature = "simbot")]
    if matches!(action, "map_bots" | "map_bots_status") {
        let valid_session = {
            let accounts = world.accounts.lock().expect("accounts");
            accounts
                .get(call.account)
                .is_some_and(|r| r.active_session == Some(call.session) && r.role.is_some())
        };
        if !valid_session {
            return "fail admin_card_denied\n".to_string();
        }
        if action == "map_bots_status" {
            let (n, active) = crate::module::simbot::map_filler::status(world);
            return format!("ok test_tool map_bots {n} active={active}\n");
        }
        let Some(target) = arg_usize(1) else {
            return "fail test_tool_map_bots\n".to_string();
        };
        let (n, active) = crate::module::simbot::map_filler::set_target_per_map(world, target);
        return format!(
            "msg Đã đặt số bot luyện công mỗi bản đồ: {n} (đang hoạt động: {active}).\nok test_tool map_bots {n} active={active}\n"
        );
    }

    let mut accounts = world.accounts.lock().expect("accounts");
    let Some(record) = accounts.get_mut(call.account) else {
        return "fail enter first\n".to_string();
    };
    if record.active_session != Some(call.session) {
        return "fail admin_card_denied\n".to_string();
    }
    let Some(role) = record.role.as_mut() else {
        return "fail enter first\n".to_string();
    };

    let mut changed = false;
    let mut global_news: Option<String> = None;
    let mut world_broadcasts: Option<(i32, Vec<String>)> = None;
    let reply = match action {
        "status" => test_tool_flags_line(role, world),
        "level" => {
            let lv = arg_i32(1).unwrap_or(role.stats.level).clamp(1, 200);
            let (msg, ch) = set_level(role, world, lv);
            changed = ch;
            msg
        }
        "exp" => {
            let n = arg_i64(1).unwrap_or(0).clamp(0, 2_000_000_000);
            let gained_lv = if n > 0 {
                changed = true;
                add_exp_with_levelup(role, world, n)
            } else {
                0
            };
            format!(
                "msg Đã thêm {n} kinh nghiệm{}.\n{}ok test_tool exp\n",
                if gained_lv > 0 {
                    format!(" (tăng {gained_lv} cấp)")
                } else {
                    String::new()
                },
                role.stats.stat_line(&world.player_tables)
            )
        }
        "exp_pct" => {
            let pct = arg_i64(1).unwrap_or(10).clamp(1, 100);
            let n = (role.stats.next_exp.max(1) as i64 * pct) / 100;
            let gained_lv = if n > 0 {
                changed = true;
                add_exp_with_levelup(role, world, n)
            } else {
                0
            };
            format!(
                "msg Đã thêm {pct}% cấp ({n} kinh nghiệm){}.\n{}ok test_tool exp_pct\n",
                if gained_lv > 0 {
                    format!(" (tăng {gained_lv} cấp)")
                } else {
                    String::new()
                },
                role.stats.stat_line(&world.player_tables)
            )
        }
        "silver" => {
            let delta = arg_i64(1).unwrap_or(0).clamp(-MAX_CARRIED_SILVER, MAX_CARRIED_SILVER);
            let next = (i64::from(role.stats.cash) + delta).clamp(0, MAX_CARRIED_SILVER);
            role.stats.cash = next as i32;
            changed = true;
            format!(
                "msg Ngân lượng: {delta:+} → {next}.\n{}ok test_tool silver\n",
                role.stats.stat_line(&world.player_tables)
            )
        }
        "silver_van" => {
            let van = arg_i32(1).unwrap_or(10).clamp(1, 100_000);
            let (msg, ch) = give(role, world, Points::Van, van);
            changed = ch;
            msg
        }
        "heal" => {
            role.stats.life = role.stats.life_max.max(1);
            role.stats.mana = role.stats.mana_max;
            role.stats.stamina = role.stats.stamina_max;
            role.status = crate::combat::CombatStatus::default();
            role.stat_dirty = true;
            changed = true;
            format!(
                "msg Đã hồi đầy sinh lực, nội lực, thể lực và xóa trạng thái xấu.\n{}ok test_tool heal\n",
                role.stats.stat_line(&world.player_tables)
            )
        }
        "flag" => {
            let Some(flag_name) = call.args.get(1).copied() else {
                return "fail test_tool_flag\n".to_string();
            };
            let on = matches!(call.args.get(2).copied(), Some("1" | "true" | "on"));
            match flag_name {
                "god" => role.dev_flags.god = on,
                "one_hit" => role.dev_flags.one_hit = on,
                "no_mana" => role.dev_flags.no_mana = on,
                "no_cd" => {
                    role.dev_flags.no_cd = on;
                    role.action_ready_frame = 0;
                    role.skill_next_cast_frame.clear();
                }
                _ => return "fail test_tool_flag\n".to_string(),
            }
            format!(
                "{}ok test_tool flag {flag_name} {}\n",
                test_tool_flags_line(role, world),
                u8::from(on)
            )
        }
        "durability" => {
            let mode = call.args.get(1).copied().unwrap_or("full");
            let mut count = 0usize;
            for slot in role.stats.equipped.iter_mut().flatten() {
                if slot.is_indestructible() || slot.max_durability <= 0 {
                    continue;
                }
                slot.durability = match mode {
                    "1" => 1,
                    "0" => 0,
                    "full" => slot.max_durability,
                    _ => return "fail test_tool_durability\n".to_string(),
                };
                count += 1;
            }
            role.stats.recalc_equip_bonuses(&world.player_tables);
            changed = true;
            let label = match mode {
                "1" => "còn 1",
                "0" => "hỏng hết (0)",
                _ => "đầy hết",
            };
            format!(
                "msg Đã chỉnh độ bền {count} món đang mặc: {label}.\n{}{}",
                role.stats.inv_lines(),
                role.stats.stat_line(&world.player_tables)
            )
        }
        "points" => {
            let kind = call.args.get(1).copied().unwrap_or("");
            let n = arg_i32(2).unwrap_or(0).clamp(1, 1_000_000_000);
            match kind {
                "skill" => {
                    let amt = n.min(Points::Skill.max());
                    let (msg, ch) = give(role, world, Points::Skill, amt);
                    changed = ch;
                    msg
                }
                "attr" => {
                    let amt = n.min(Points::Attribute.max());
                    let (msg, ch) = give(role, world, Points::Attribute, amt);
                    changed = ch;
                    msg
                }
                "repute" => {
                    let amt = n.min(100_000);
                    role.stats.add_repute(amt);
                    let (msg, ch) = received(role, world, amt, "điểm danh vọng");
                    changed = ch;
                    msg
                }
                "lead" => {
                    let amt = n.min(Points::Lead.max());
                    let (msg, ch) = give(role, world, Points::Lead, amt);
                    changed = ch;
                    msg
                }
                _ => "fail test_tool_points\n".to_string(),
            }
        }
        "faction" => {
            let self_hash = crate::team::fnv1a(call.account);
            let w = role.world;
            match call.args.get(1).copied() {
                Some("none") => {
                    let (mut msg, ch) = reset_to_white(role, world);
                    let pcurse_line = format!("pcurse {self_hash} none\n");
                    msg.push_str(&pcurse_line);
                    world_broadcasts = Some((w, vec![pcurse_line]));
                    changed = ch;
                    msg
                }
                Some(s) => match s.parse::<usize>().ok().filter(|&i| i < FACTIONS.len()) {
                    Some(idx) => {
                        // Approved spec: switching faction in Công cụ thử leaves NO sect skills pre-learned.
                        let (mut msg, ch) = switch_faction_inner(role, world, idx, false);
                        let pcurse_line = format!("pcurse {self_hash} none\n");
                        msg.push_str(&pcurse_line);
                        world_broadcasts = Some((w, vec![pcurse_line]));
                        changed = ch;
                        msg
                    }
                    None => "fail test_tool_faction\n".to_string(),
                },
                None => "fail test_tool_faction\n".to_string(),
            }
        }
        "skills_learn_basic" => {
            let (msg, ch) = learn_basic_skills(role, world);
            changed = ch;
            msg
        }
        "skills_max" => {
            let (msg, ch) = max_all_shxt_skills(role, world);
            changed = ch;
            msg
        }
        "skills_reset" => {
            let (mut msg, ch) = reset_skills(role, world);
            msg.push_str("skills_end\n");
            changed = ch;
            msg
        }
        "skills_90_learn" | "skills_90" => {
            // SHXT scope: strictly cap at skill 90 (never 120/150).
            let max = matches!(call.args.get(1).copied(), Some("max")) || action == "skills_90";
            let (msg, ch) = learn(role, world, false, max);
            changed = ch;
            msg
        }
        "skills_90_remove" => {
            let (msg, ch) = remove_90_skills(role, world);
            changed = ch;
            msg
        }
        "gold_set" => match arg_usize(1).and_then(|i| GOLD_SETS.get(i)).copied() {
            Some((_, set_id)) => {
                let (msg, ch) = grant(role, world, Action::Gold(set_id));
                changed = ch;
                msg
            }
            None => "fail test_tool_gold_set\n".to_string(),
        },
        "than_hanh_phu" => {
            let uid = next_uid(world);
            let mut item = world
                .item_catalog
                .make_lua_item(ITEM_GENRE_MAGIC, 1, 1266, 1, 0, uid)
                .unwrap_or_else(|| ItemInstance {
                    uid,
                    name: "Thần Hành Phù".to_string(),
                    genre: ITEM_GENRE_MAGIC,
                    count: 1,
                    detail: 1,
                    particular: 1266,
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
                    icon: r"\spr\item\special\obj_townportal.spr".to_string(),
                    obj_idx: 38,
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
                    stack: jx_item::StackRule::NONE,
                });
            item.price = 0;
            if role.stats.add_to_bag(item).is_err() {
                "msg Hành trang không đủ chỗ nhận Thần Hành Phù!\nfail bag_full\n".to_string()
            } else {
                changed = true;
                format!(
                    "msg Đã nhận [Thần Hành Phù] vào hành trang.\n{}ok test_tool than_hanh_phu\n",
                    role.stats.inv_lines()
                )
            }
        }
        "boss" => {
            let (msg, ch, news) = spawn_gold_boss(role, world, BossTier::Small, None);
            changed = ch;
            global_news = news;
            msg
        }
        // --- Stage 2: Item search & custom 6-line blue equip ---
        "item_search" => {
            let cat = call.args.get(1).copied().unwrap_or("all");
            let query = call.args.get(2..).map(|s| s.join(" ")).unwrap_or_default();
            tt_item_search(world, cat, &query)
        }
        "item_add" => {
            let Some(key) = call.args.get(1).copied() else {
                return "fail test_tool_item_add\n".to_string();
            };
            let qty = call
                .args
                .get(2)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(1)
                .clamp(1, 99);
            let (msg, ch) = tt_item_add(role, world, key, qty);
            changed = ch;
            msg
        }
        "item_magic_opts" => {
            let detail = arg_i32(1).unwrap_or(-1);
            let slot = arg_usize(2).unwrap_or(99);
            let series = arg_i32(3).unwrap_or(0).clamp(0, 4) as u8;
            tt_item_magic_opts(world, detail, slot, series)
        }
        "item_create_custom" => {
            let (msg, ch) = tt_item_create_custom(role, world, &call.args[1..]);
            changed = ch;
            msg
        }
        "item_create_random" => {
            let Some(key) = call.args.get(1).copied() else {
                return "fail test_tool_item_random\n".to_string();
            };
            let (msg, ch) = tt_item_create_random(role, world, key);
            changed = ch;
            msg
        }
        "bag_clear" => {
            let count = role.stats.bag.len();
            role.stats.bag.clear();
            role.inv_dirty = true;
            role.stat_dirty = true;
            changed = true;
            format!(
                "msg Đã xóa {count} vật phẩm trong Hành trang.\n{}{}ok test_tool bag_clear\n",
                role.stats.inv_lines(),
                role.stats.stat_line(&world.player_tables)
            )
        }
        // --- Stage 3: Map list, warp & coordinate teleport ---
        "map_list" => tt_map_list(world),
        "map" => {
            let Some(dest_world) = arg_i32(1) else {
                return "fail test_tool_map\n".to_string();
            };
            let prev_world = role.world;
            let reply = tt_warp_world(role, world, call.account, dest_world);
            if prev_world != role.world {
                drop(accounts);
                push_to_world_others(
                    world,
                    call.account,
                    prev_world,
                    &format!("pleave {}\n", crate::team::fnv1a(call.account)),
                );
                save_account_snapshot(world, call.account);
                return reply;
            }
            reply
        }
        "tp_client" => {
            let (Some(cx), Some(cy)) = (arg_i32(1), arg_i32(2)) else {
                return "fail test_tool_tp\n".to_string();
            };
            let px = cx.saturating_mul(256).saturating_add(128);
            let py = cy.saturating_mul(512).saturating_add(256);
            tt_teleport_px(role, world, px, py)
        }
        "tp_px" => {
            let (Some(px), Some(py)) = (arg_i32(1), arg_i32(2)) else {
                return "fail test_tool_tp\n".to_string();
            };
            tt_teleport_px(role, world, px, py)
        }
        // --- Stage 4: Monster search, spawn, Gold Boss, kill/clear, no-spawn ---
        "mob_status" => tt_mob_status(world, role.world),
        "mob_search" => {
            let query = call.args.get(1..).map(|s| s.join(" ")).unwrap_or_default();
            let module = world.modules.get::<AdminCardModule>();
            let mut out = module
                .map(|m| tt_mob_search(m, world, role.world, &query))
                .unwrap_or_else(|| "tt_mob_list_begin\ntt_mob_list_end\n".to_string());
            out.push_str(&tt_mob_status(world, role.world));
            out
        }
        "mob_spawn" => tt_mob_spawn(role, world, call.account, &call.args[1..]),
        "mob_dummy" => tt_mob_spawn_dummy(role, world),
        "mob_boss_zone" => tt_mob_boss_zone(role, world),
        "boss_hk" => {
            let tier = match call.args.get(1).copied() {
                Some("big") => BossTier::Big,
                _ => BossTier::Small,
            };
            let tpl = call
                .args
                .get(2)
                .and_then(|s| if *s == "random" { None } else { s.parse::<i32>().ok() });
            let (msg, ch, news) = spawn_gold_boss(role, world, tier, tpl);
            changed = ch;
            global_news = news;
            msg
        }
        "mob_kill_all" => {
            let w = role.world;
            let (msg, evs) = tt_mob_kill_all(role, world);
            world_broadcasts = Some((w, evs));
            msg
        }
        "mob_clear_all" => {
            let w = role.world;
            let (msg, evs) = tt_mob_clear_all(role, world);
            world_broadcasts = Some((w, evs));
            msg
        }
        "mob_no_spawn" => {
            let on = matches!(call.args.get(1).copied(), Some("1" | "true" | "on"));
            {
                let mut paused = world.no_spawn_worlds.lock().expect("no_spawn_worlds");
                if on {
                    paused.insert(role.world);
                } else {
                    paused.remove(&role.world);
                }
            }
            let mut out = format!(
                "msg Dừng sinh quái (map {}): {}.\n",
                role.world,
                if on { "Bật" } else { "Tắt" }
            );
            out.push_str(&test_tool_flags_line(role, world));
            out.push_str(&tt_mob_status(world, role.world));
            out
        }
        _ => "fail test_tool_unknown\n".to_string(),
    };
    drop(accounts);
    if let Some((wid, evs)) = world_broadcasts {
        for line in evs {
            push_to_world_others(world, "", wid, &line);
        }
    }
    if let Some(news) = global_news {
        broadcast_global_news(world, &news);
    }
    if changed {
        save_account_snapshot(world, call.account);
    }
    reply
}

// ---------------------------------------------------------------------------
// Helpers: text folding & protocol sanitization
// ---------------------------------------------------------------------------

fn tt_clean(s: &str) -> String {
    s.replace(['|', '\r', '\n'], " ").trim().to_string()
}

pub(crate) fn fold_vi(s: &str) -> String {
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

fn query_matches(folded_haystack: &str, tokens: &[String]) -> bool {
    tokens.is_empty() || tokens.iter().all(|tok| folded_haystack.contains(tok.as_str()))
}

fn query_tokens(query: &str) -> Vec<String> {
    fold_vi(query.trim())
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

// ---------------------------------------------------------------------------
// Stage 2: Item search, add to bag, and custom 6-line blue equipment
// ---------------------------------------------------------------------------

const TT_ITEM_LIMIT: usize = 100;
const SERIES_SHORT: [&str; 5] = ["Kim", "Mộc", "Thủy", "Hỏa", "Thổ"];

fn tt_equip_detail_name(detail: u16) -> &'static str {
    BLUE_SLOTS
        .get(detail as usize)
        .copied()
        .unwrap_or(if detail == 10 { "Ngựa" } else { "Trang bị" })
}

fn tt_item_search(world: &World, cat: &str, query: &str) -> String {
    let tokens = query_tokens(query);
    let catalog = &world.item_catalog;
    let mut rows: Vec<String> = Vec::new();
    let mut total = 0usize;

    let mut push_row = |line: String| {
        total += 1;
        if rows.len() < TT_ITEM_LIMIT {
            rows.push(line);
        }
    };

    if matches!(cat, "all" | "equip" | "horse") {
        for tpl in &catalog.templates {
            let is_horse = tpl.detail == 10;
            if cat == "horse" && !is_horse {
                continue;
            }
            if cat == "equip" && is_horse {
                continue;
            }
            let folded = fold_vi(&format!("{} {} {} {}", tpl.name, tpl.detail, tpl.particular, tpl.level));
            if !query_matches(&folded, &tokens) {
                continue;
            }
            let item_cat = if is_horse { "horse" } else { "equip" };
            let custom = u8::from(!is_horse && tpl.detail <= 9);
            let fixed_series = tpl.req_series.map(i32::from).unwrap_or(-1);
            let summary = format!(
                "{} · cấp {} · yc cấp {}",
                tt_equip_detail_name(u16::from(tpl.detail)),
                tpl.level,
                tpl.req_level
            );
            let key = format!("eq:{}:{}:{}", tpl.detail, tpl.particular, tpl.level);
            push_row(format!(
                "tt_item {key}|{item_cat}|{}|{}|0|{custom}|{fixed_series}|{}|{}\n",
                tpl.detail,
                tpl.level,
                tt_clean(&tpl.name),
                tt_clean(&summary)
            ));
        }
    }

    if matches!(cat, "all" | "gold") {
        for ge in &catalog.gold_equips {
            let folded = fold_vi(&format!("{} {} {}", ge.name, ge.gold_id, ge.set_id));
            if !query_matches(&folded, &tokens) {
                continue;
            }
            let summary = format!(
                "Hoàng Kim · {} · hệ {} · yc cấp {}",
                tt_equip_detail_name(ge.detail),
                SERIES_SHORT.get(ge.series as usize).copied().unwrap_or("?"),
                ge.req_level
            );
            push_row(format!(
                "tt_item ge:{}|gold|{}|{}|2|0|{}|{}|{}\n",
                ge.gold_id,
                ge.detail,
                ge.level,
                ge.series,
                tt_clean(&ge.name),
                tt_clean(&summary)
            ));
        }
    }

    if matches!(cat, "all" | "potion") {
        for (idx, pt) in catalog.potions.iter().enumerate() {
            let folded = fold_vi(&format!("{} {} {}", pt.name, pt.detail, pt.level));
            if !query_matches(&folded, &tokens) {
                continue;
            }
            let summary = format!("Dược phẩm · cấp {} · giá {}", pt.level, pt.price);
            push_row(format!(
                "tt_item pt:{}:{}|potion|{}|{}|0|0|-1|{}|{}\n",
                pt.detail,
                pt.level,
                pt.detail,
                idx,
                tt_clean(&pt.name),
                tt_clean(&summary)
            ));
        }
    }

    if matches!(cat, "all" | "magic") {
        for si in &catalog.simple_items {
            let folded = fold_vi(&format!("{} {} {} {}", si.name, si.genre, si.detail, si.particular));
            if !query_matches(&folded, &tokens) {
                continue;
            }
            let summary = format!(
                "Vật phẩm ({},{},{}) · giá {}",
                si.genre, si.detail, si.particular, si.price
            );
            push_row(format!(
                "tt_item si:{}:{}:{}|magic|{}|1|0|0|-1|{}|{}\n",
                si.genre,
                si.detail,
                si.particular,
                si.detail,
                tt_clean(&si.name),
                tt_clean(&summary)
            ));
        }
    }

    let mut out = format!("tt_item_list_begin {total}\n");
    for r in rows {
        out.push_str(&r);
    }
    out.push_str("tt_item_list_end\n");
    out
}

fn tt_make_item_by_key(world: &World, key: &str, series: u8) -> Option<ItemInstance> {
    let catalog = &world.item_catalog;
    let uid = next_uid(world);
    let mut parts = key.split(':');
    match parts.next()? {
        "eq" => {
            let detail = parts.next()?.parse::<u8>().ok()?;
            let particular = parts.next()?.parse::<u8>().ok()?;
            let level = parts.next()?.parse::<i32>().ok()?;
            let tpl = catalog.find_equip_template(u16::from(detail), u16::from(particular), level)?;
            let eff_series = tpl.req_series.unwrap_or(series).min(4);
            Some(crate::item::ItemCatalog::build_equip_instance(tpl, eff_series, Vec::new(), uid))
        }
        "ge" => {
            let gold_id = parts.next()?.parse::<i32>().ok()?;
            catalog.make_gold_equip_by_id(gold_id, uid, u64::from(uid))
        }
        "pt" => {
            let detail = parts.next()?.parse::<u8>().ok()?;
            let level = parts.next()?.parse::<i32>().ok()?;
            catalog.make_potion(uid, detail, level, 1)
        }
        "si" => {
            let genre = parts.next()?.parse::<u8>().ok()?;
            let detail = parts.next()?.parse::<u16>().ok()?;
            let particular = parts.next()?.parse::<u16>().ok()?;
            catalog.make_lua_item(genre, detail, particular, 1, series.min(4), uid)
        }
        "ore" => {
            let detail = parts.next()?.parse::<u16>().ok()?;
            let particular = parts.next()?.parse::<u16>().ok()?;
            let level = parts.next()?.parse::<i32>().ok()?.clamp(1, 10);
            catalog.make_ore(detail, particular, level, series.min(4), 0, uid)
        }
        _ => None,
    }
}

fn tt_key_stack_limit(world: &World, key: &str) -> Option<u16> {
    let mut parts = key.split(':');
    match parts.next()? {
        "pt" => None,
        "si" => {
            let genre = parts.next()?.parse::<u8>().ok()?;
            let detail = parts.next()?.parse::<u16>().ok()?;
            let particular = parts.next()?.parse::<u16>().ok()?;
            let tpl = world.item_catalog.find_simple_item(genre, detail, particular)?;
            tpl.stack.is_stackable().then_some(tpl.stack.limit())
        }
        _ => None,
    }
}

fn tt_item_add(role: &mut Role, world: &World, key: &str, qty: u16) -> (String, bool) {
    let want = qty.clamp(1, 99);
    let series = role.stats.series;
    let stack_cap = tt_key_stack_limit(world, key);

    if let Some(cap) = stack_cap {
        let mut remaining = want;
        let mut added_total: u16 = 0;
        let mut last_tab = 0u8;
        let mut item_name = String::new();
        while remaining > 0 {
            let chunk = remaining.min(cap);
            let Some(mut item) = tt_make_item_by_key(world, key, series) else {
                return ("msg Không tìm thấy vật phẩm tương ứng.\nfail item_not_found\n".into(), false);
            };
            if item.is_ore() {
                break;
            }
            item.count = chunk;
            if item_name.is_empty() {
                item_name = item.name.clone();
            }
            match role.stats.add_to_bag(item) {
                Ok((tab, _, _)) => {
                    last_tab = tab;
                    added_total = added_total.saturating_add(chunk);
                    remaining = remaining.saturating_sub(chunk);
                }
                Err(_) => break,
            }
        }
        if added_total > 0 {
            return (
                format!(
                    "msg Đã thêm {added_total} × [{item_name}] vào hành trang (trang {}).\n{}ok test_tool item_add\n",
                    last_tab + 1,
                    role.stats.inv_lines()
                ),
                true,
            );
        }
        if remaining == want && !item_name.is_empty() {
            return ("msg Hành trang không đủ chỗ trống!\nfail bag_full\n".into(), false);
        }
    }

    let repeat = want.min(20);
    let mut added = 0u16;
    let mut last_tab = 0u8;
    let mut item_name = String::new();
    for _ in 0..repeat {
        let Some(item) = tt_make_item_by_key(world, key, series) else {
            if added == 0 {
                return ("msg Không tìm thấy vật phẩm tương ứng.\nfail item_not_found\n".into(), false);
            }
            break;
        };
        if item_name.is_empty() {
            item_name = item.name.clone();
        }
        match role.stats.add_to_bag(item) {
            Ok((tab, _, _)) => {
                last_tab = tab;
                added += 1;
            }
            Err(_) => break,
        }
    }
    if added == 0 {
        return ("msg Hành trang không đủ chỗ trống!\nfail bag_full\n".into(), false);
    }
    let label = if added > 1 {
        format!("{added} × [{item_name}]")
    } else {
        format!("[{item_name}]")
    };
    (
        format!(
            "msg Đã thêm {label} vào hành trang (trang {}).\n{}ok test_tool item_add\n",
            last_tab + 1,
            role.stats.inv_lines()
        ),
        true,
    )
}

fn tt_item_magic_opts(world: &World, detail: i32, slot: usize, series: u8) -> String {
    let mut out = format!("tt_magic_opts_begin {slot}\n");
    if (0..=9).contains(&detail) && slot <= 5 {
        let rows = world
            .item_catalog
            .valid_magic_rows_for_slot(detail as u8, slot, series);
        for r in rows {
            out.push_str(&format!(
                "tt_magic_opt {}|{}|{}|{}|{}|{}\n",
                r.attr_id, r.req_level, r.min_val, r.max_val, r.min_val3, r.max_val3
            ));
        }
    }
    out.push_str("tt_magic_opts_end\n");
    out
}

fn tt_item_create_custom(role: &mut Role, world: &World, args: &[&str]) -> (String, bool) {
    let (Some(detail), Some(particular), Some(level), Some(series)) = (
        args.first().and_then(|v| v.parse::<u8>().ok()),
        args.get(1).and_then(|v| v.parse::<u8>().ok()),
        args.get(2).and_then(|v| v.parse::<i32>().ok()),
        args.get(3).and_then(|v| v.parse::<u8>().ok()),
    ) else {
        return ("fail test_tool_item_custom_args\n".into(), false);
    };
    let mut lines: Vec<(u16, i32, i32)> = Vec::new();
    for tok in args.iter().skip(4).take(6) {
        let mut p = tok.split(':');
        let (Some(attr), Some(lv), Some(val)) = (
            p.next().and_then(|v| v.parse::<u16>().ok()),
            p.next().and_then(|v| v.parse::<i32>().ok()),
            p.next().and_then(|v| v.parse::<i32>().ok()),
        ) else {
            return ("fail test_tool_item_custom_line\n".into(), false);
        };
        lines.push((attr, lv, val));
    }
    let uid = next_uid(world);
    let item = match world
        .item_catalog
        .build_custom_blue_equip(detail, particular, level, series, &lines, uid)
    {
        Ok(it) => it,
        Err(code) => {
            let text = match code {
                "duplicate_attr" => "Trùng thuộc tính giữa các dòng trên cùng 1 món.",
                "invalid_magic_line" => "Dòng thuộc tính không hợp lệ với vị trí / ngũ hành.",
                "template_not_found" => "Không tìm thấy mẫu trang bị.",
                _ => "Loại trang bị không hỗ trợ tạo dòng xanh.",
            };
            return (format!("msg {text}\nfail {code}\n"), false);
        }
    };
    let name = item.name.clone();
    let line_cnt = item.magic.len();
    let eff_series = item.series;
    match role.stats.add_to_bag(item) {
        Ok((tab, _, _)) => (
            format!(
                "msg Đã tạo [{}] hệ {}, {line_cnt} dòng xanh vào trang {}.\n{}ok test_tool item_create_custom\n",
                name,
                SERIES_SHORT.get(eff_series as usize).copied().unwrap_or("?"),
                tab + 1,
                role.stats.inv_lines()
            ),
            true,
        ),
        Err(_) => ("msg Hành trang không đủ chỗ trống!\nfail bag_full\n".into(), false),
    }
}

fn tt_item_create_random(role: &mut Role, world: &World, key: &str) -> (String, bool) {
    let mut parts = key.split(':');
    if parts.next() != Some("eq") {
        return ("msg Chỉ hỗ trợ tạo ngẫu nhiên 6 dòng cho trang bị (detail 0–9).\nfail invalid_detail\n".into(), false);
    }
    let (Some(detail), Some(particular), Some(level)) = (
        parts.next().and_then(|v| v.parse::<u8>().ok()),
        parts.next().and_then(|v| v.parse::<u8>().ok()),
        parts.next().and_then(|v| v.parse::<i32>().ok()),
    ) else {
        return ("fail test_tool_item_random_key\n".into(), false);
    };
    let uid = next_uid(world);
    let now = world.frames.load(Ordering::Relaxed);
    let seed = now ^ u64::from(uid).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let random_series = (seed % 5) as u8;
    let item = match world.item_catalog.roll_random_blue_max_6(
        detail,
        particular,
        level,
        random_series,
        uid,
        seed,
    ) {
        Ok(it) => it,
        Err(code) => {
            return (format!("msg Không thể tạo trang bị ngẫu nhiên ({code}).\nfail {code}\n"), false);
        }
    };
    let name = item.name.clone();
    let line_cnt = item.magic.len();
    let eff_series = item.series;
    match role.stats.add_to_bag(item) {
        Ok((tab, _, _)) => (
            format!(
                "msg Đã tạo ngẫu nhiên [{}] hệ {}, {line_cnt} dòng max vào trang {}.\n{}ok test_tool item_create_random\n",
                name,
                SERIES_SHORT.get(eff_series as usize).copied().unwrap_or("?"),
                tab + 1,
                role.stats.inv_lines()
            ),
            true,
        ),
        Err(_) => ("msg Hành trang không đủ chỗ trống!\nfail bag_full\n".into(), false),
    }
}

// ---------------------------------------------------------------------------
// Stage 3: Map listing, cross-map warp & coordinate teleport
// ---------------------------------------------------------------------------

fn classify_map_group(world_id: i32, name: &str) -> &'static str {
    let f = fold_vi(name);
    if matches!(world_id, 1 | 11 | 20 | 37 | 53 | 54 | 78 | 80 | 99 | 100 | 101 | 121 | 153 | 162 | 174 | 176)
        || f.contains(" thanh")
        || f.contains("huyen")
        || f.contains("thon")
        || f.contains("tran")
    {
        "Thành / Thôn"
    } else if f.contains("thieu lam")
        || f.contains("thien vuong")
        || f.contains("duong mon")
        || f.contains("ngu doc")
        || f.contains("nga mi")
        || f.contains("thuy yen")
        || f.contains("cai bang")
        || f.contains("thien nhan")
        || f.contains("vo dang")
        || f.contains("con lon")
    {
        "Môn phái"
    } else if f.contains("dao")
        || f.contains("phong lang")
        || f.contains("tong kim")
        || f.contains("nha lao")
        || f.contains("chien truong")
    {
        "Đảo / Khác"
    } else if f.contains("dong")
        || f.contains("me cung")
        || f.contains("tang")
        || f.contains("hang")
        || f.contains("ham")
        || f.contains("thap")
        || f.contains("lang")
    {
        "Động / Bãi phụ"
    } else {
        "Bãi luyện công"
    }
}

fn tt_map_list(world: &World) -> String {
    let mut lv_ranges: HashMap<i32, (i16, i16)> = HashMap::new();
    {
        let npcs = world.npcs.lock().expect("npcs");
        for npc in npcs.iter() {
            if npc.kind != 0 {
                continue;
            }
            lv_ranges
                .entry(npc.world)
                .and_modify(|(lo, hi)| {
                    *lo = (*lo).min(npc.level);
                    *hi = (*hi).max(npc.level);
                })
                .or_insert((npc.level, npc.level));
        }
    }
    let mut ids: Vec<i32> = world.loaded_worlds.keys().copied().collect();
    ids.sort_unstable();
    let mut out = String::from("tt_map_list_begin\n");
    for wid in ids {
        let name = world.map_names.label(wid);
        let group = classify_map_group(wid, &name);
        let (lo, hi) = lv_ranges.get(&wid).copied().unwrap_or((0, 0));
        out.push_str(&format!(
            "tt_map {wid}|{}|{}|{lo}|{hi}\n",
            tt_clean(group),
            tt_clean(&name)
        ));
    }
    out.push_str("tt_map_list_end\n");
    out
}

fn tt_is_walkable(world: &World, world_id: i32, x: i32, y: i32) -> bool {
    let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(x, y);
    world
        .obstacles
        .get(&(world_id, rx, ry))
        .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy))
}

fn tt_find_walkable_near(world: &World, world_id: i32, x: i32, y: i32, max_ring: i32) -> Option<(i32, i32)> {
    if tt_is_walkable(world, world_id, x, y) {
        return Some((x, y));
    }
    for ring in 1..=max_ring {
        let step = ring * 32;
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs() != ring && dy.abs() != ring {
                    continue;
                }
                let cx = x + dx * 32;
                let cy = y + dy * 32;
                if step >= 0 && tt_is_walkable(world, world_id, cx, cy) {
                    return Some((cx, cy));
                }
            }
        }
    }
    None
}

fn tt_warp_world(role: &mut Role, world: &World, acct: &str, dest_world: i32) -> String {
    if !world.loaded_worlds.contains_key(&dest_world) {
        return format!("msg Bản đồ {dest_world} chưa được nạp trên máy chủ.\nfail map_not_loaded\n");
    }
    let (wx, wy) = world
        .default_revive
        .get(&dest_world)
        .copied()
        .or_else(|| world.loaded_worlds.get(&dest_world).copied())
        .unwrap_or((role.x, role.y));
    let (wx, wy) = tt_find_walkable_near(world, dest_world, wx, wy, 12).unwrap_or((wx, wy));
    let prev_world = role.world;
    let prev_fight = role.stats.fight_state;
    role.world = dest_world;
    role.x = wx;
    role.y = wy;
    role.last_trap_id = 0;
    role.last_move_at = None;
    role.open_box_at = None;
    role.open_shop_at = None;
    role.open_shop_id = 0;
    role.open_ktc = false;
    role.dialog = None;
    if prev_world != dest_world {
        let mut npcs = world.npcs.lock().expect("npcs");
        for npc in npcs.iter_mut() {
            if npc.aggro.as_deref() == Some(acct) {
                npc.aggro = None;
            }
        }
    }
    let _ = crate::listen::world_data::sync_world_transition_fight_state(
        &world.safe_zones,
        prev_world,
        prev_fight,
        role,
    );
    let map_name = world.map_names.label(dest_world);
    format!(
        "warp {dest_world} {wx} {wy}\nmsg Đã dịch chuyển đến {map_name} ({}/{}).\n{}{}ok test_tool map {dest_world}\n",
        wx / 256,
        wy / 512,
        role.stats.stat_line(&world.player_tables),
        test_tool_flags_line(role, world)
    )
}

fn tt_teleport_px(role: &mut Role, world: &World, px: i32, py: i32) -> String {
    let Some((tx, ty)) = tt_find_walkable_near(world, role.world, px, py, 12) else {
        return format!(
            "msg Không tìm thấy ô trống gần {}/{}.\nfail blocked\n",
            px / 256,
            py / 512
        );
    };
    role.x = tx;
    role.y = ty;
    role.last_move_at = None;
    role.last_trap_id = 0;
    format!(
        "warp {} {tx} {ty}\nmsg Dịch chuyển tới {}/{}.\nok test_tool tp {tx} {ty}\n",
        role.world,
        tx / 256,
        ty / 512
    )
}

// ---------------------------------------------------------------------------
// Stage 4: Monster search, spawn, Gold Boss, kill all, clear all, no-spawn
// ---------------------------------------------------------------------------

const TT_MOB_LIMIT: usize = 80;
const DEV_NO_REVIVE_TICKS: u64 = 1_000_000_000_000;

fn ensure_npc_names_loaded(module: &AdminCardModule, world: &World) {
    if let Ok(guard) = module.npc_names.read() {
        if !guard.is_empty() {
            return;
        }
    }
    let mut entries = Vec::new();
    if let Ok(root) = world.root.lock() {
        if let Ok(txt) = root.read_text(r"\settings\NpcS.txt") {
            let tab = jx_data::TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let template_id = (row - 2) as i32;
                let raw_name = tab.get(row, "Name").unwrap_or("").trim();
                let name = if raw_name.is_empty() {
                    format!("NPC #{template_id}")
                } else {
                    jx_legacy_loader::combat::translate_npc_name_vi(&root, raw_name)
                };
                let kind = tab.get_int(row, "Kind", 0) as i16;
                let series = tab.get_int(row, "Series", 0);
                let folded = fold_vi(&format!("{name} {template_id}"));
                entries.push(NpcNameEntry {
                    template_id,
                    name,
                    folded,
                    kind,
                    series,
                });
            }
        }
    }
    if let Ok(mut guard) = module.npc_names.write() {
        if guard.is_empty() {
            *guard = entries;
        }
    }
}

fn tt_mob_status(world: &World, world_id: i32) -> String {
    let npcs = world.npcs.lock().expect("npcs");
    let mut alive = 0usize;
    let mut bosses = 0usize;
    for npc in npcs.iter() {
        if npc.world == world_id && npc.kind == 0 && !npc.state.is_dead() {
            alive += 1;
            if npc.elite > 0 {
                bosses += 1;
            }
        }
    }
    drop(npcs);
    let no_spawn = world
        .no_spawn_worlds
        .lock()
        .expect("no_spawn_worlds")
        .contains(&world_id);
    format!("tt_mob_status {alive} {bosses} {}\n", u8::from(no_spawn))
}

fn tt_mob_search(module: &AdminCardModule, world: &World, world_id: i32, query: &str) -> String {
    ensure_npc_names_loaded(module, world);
    let tokens = query_tokens(query);
    let here_set: HashSet<i32> = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter()
            .filter(|n| n.world == world_id && n.kind == 0)
            .map(|n| n.template)
            .collect()
    };
    let guard = module.npc_names.read().expect("npc_names");
    let mut matches: Vec<&NpcNameEntry> = guard
        .iter()
        .filter(|e| e.kind == 0 && query_matches(&e.folded, &tokens))
        .collect();
    matches.sort_by_key(|e| (!here_set.contains(&e.template_id), e.name.as_str(), e.template_id));
    let mut out = String::from("tt_mob_list_begin\n");
    for e in matches.into_iter().take(TT_MOB_LIMIT) {
        let here = u8::from(here_set.contains(&e.template_id));
        out.push_str(&format!(
            "tt_mob {}|{here}|{}|{}|{}\n",
            e.template_id,
            e.series,
            e.kind,
            tt_clean(&e.name)
        ));
    }
    out.push_str("tt_mob_list_end\n");
    out
}

fn tt_mob_spawn(role: &Role, world: &World, acct: &str, args: &[&str]) -> String {
    let Some(tpl_id) = args.first().and_then(|v| v.parse::<i32>().ok()) else {
        return "fail test_tool_mob_spawn\n".to_string();
    };
    let req_lv = args.get(1).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let count = args.get(2).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 50);
    let req_series = args.get(3).and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1);
    let is_boss = matches!(args.get(4).copied(), Some("1" | "true" | "on"));
    let aggro = matches!(args.get(5).copied(), Some("1" | "true" | "on"));

    let (default_lv, default_name) = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter()
            .find(|n| n.world == role.world && n.template == tpl_id)
            .map(|n| (n.level, n.base_name.clone()))
            .unwrap_or_else(|| (role.stats.level.clamp(1, 200) as i16, format!("Quái #{tpl_id}")))
    };
    let lv = if req_lv > 0 { req_lv.clamp(1, 200) as i16 } else { default_lv };
    let elite = u8::from(is_boss);
    let base_name = world
        .modules
        .get::<AdminCardModule>()
        .and_then(|m| {
            ensure_npc_names_loaded(m, world);
            m.npc_names
                .read()
                .ok()
                .and_then(|g| g.iter().find(|e| e.template_id == tpl_id).map(|e| e.name.clone()))
        })
        .unwrap_or(default_name);

    let mut next_id = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1)
    };
    let mut spawned = Vec::with_capacity(count);
    for i in 0..count {
        let angle = (i as f64) * std::f64::consts::TAU / (count.max(1) as f64);
        let radius = if count == 1 { 64.0 } else { 96.0 + (i / 12) as f64 * 48.0 };
        let ox = role.x + (angle.cos() * radius) as i32;
        let oy = role.y + (angle.sin() * radius * 1.5) as i32;
        let (sx, sy) = tt_find_walkable_near(world, role.world, ox, oy, 6).unwrap_or((ox, oy));
        let mob_opt = {
            let root = world.root.lock().expect("root");
            crate::combat::build_npc_from_template(
                &root,
                &world.npc_templates,
                next_id,
                role.world,
                tpl_id,
                lv,
                sx,
                sy,
                base_name.clone(),
                elite,
            )
        };
        if let Some(mut mob) = mob_opt {
            if (0..=4).contains(&req_series) {
                mob.series = req_series as u8;
            }
            mob.revive_ticks = DEV_NO_REVIVE_TICKS;
            if aggro {
                mob.aggro = Some(acct.to_string());
            }
            next_id = next_id.saturating_add(1);
            spawned.push(mob);
        }
    }
    let n = spawned.len();
    if n > 0 {
        world.npcs.lock().expect("npcs").extend(spawned);
    }
    let mut out = format!(
        "msg Đã sinh {n} {base_name} (cấp {lv}{}).\n",
        if is_boss { ", trùm" } else { "" }
    );
    out.push_str(&tt_mob_status(world, role.world));
    out
}

const WOODEN_DUMMY_TEMPLATE_ID: i32 = 413; // `Cọc gỗ` (row 415 in settings/NpcS.txt)
const WOODEN_DUMMY_HP: i32 = 5_000_000;

fn tt_mob_spawn_dummy(role: &Role, world: &World) -> String {
    let new_id = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1)
    };
    let (sx, sy) = tt_find_walkable_near(world, role.world, role.x + 80, role.y, 6)
        .unwrap_or((role.x + 80, role.y));
    let dummy_opt = {
        let root = world.root.lock().expect("root");
        crate::combat::build_npc_from_template(
            &root,
            &world.npc_templates,
            new_id,
            role.world,
            WOODEN_DUMMY_TEMPLATE_ID,
            role.stats.level.clamp(1, 200) as i16,
            sx,
            sy,
            "Cọc Gỗ (5M HP)".to_string(),
            0,
        )
    };
    let Some(mut dummy) = dummy_opt else {
        return format!(
            "msg Thiếu mẫu Cọc gỗ ({WOODEN_DUMMY_TEMPLATE_ID}) trong settings/NpcS.txt.\nfail dummy_template_missing\n"
        );
    };
    dummy.name = "Cọc Gỗ (5M HP)".to_string();
    dummy.base_name = "Cọc Gỗ (5M HP)".to_string();
    dummy.kind = 0;
    dummy.hp = WOODEN_DUMMY_HP;
    dummy.hp_max = WOODEN_DUMMY_HP;
    dummy.def = 0;
    dummy.ar = 0;
    dummy.min_dmg = 0;
    dummy.max_dmg = 0;
    dummy.walk_speed = 0;
    dummy.run_speed = 0;
    dummy.ai_mode = 4;
    dummy.vision_radius = 0;
    dummy.active_radius = 0;
    dummy.current_active_radius = 0;
    dummy.phys_res = 0;
    dummy.fire_res = 0;
    dummy.cold_res = 0;
    dummy.light_res = 0;
    dummy.poison_res = 0;
    dummy.life_replenish = 0;
    dummy.exp = 0;
    dummy.has_drops = false;
    dummy.revive_ticks = DEV_NO_REVIVE_TICKS;
    dummy.aggro = None;
    world.npcs.lock().expect("npcs").push(dummy);
    let mut out = format!(
        "msg Đã triệu hồi Cọc Gỗ (5.000.000 HP) tại {}/{}.\n",
        sx / 256,
        sy / 512
    );
    out.push_str(&tt_mob_status(world, role.world));
    out
}

fn tt_mob_boss_zone(role: &Role, world: &World) -> String {
    let pick = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter()
            .filter(|n| n.world == role.world && n.kind == 0)
            .max_by_key(|n| (n.elite, n.level))
            .map(|n| (n.template, n.level, n.base_name.clone()))
    };
    let Some((tpl_id, lv, name)) = pick else {
        return "msg Bản đồ này không có quái để gọi trùm bãi.\n".to_string();
    };
    let new_id = {
        let npcs = world.npcs.lock().expect("npcs");
        npcs.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1)
    };
    let (sx, sy) = tt_find_walkable_near(world, role.world, role.x + 96, role.y, 6)
        .unwrap_or((role.x + 96, role.y));
    let boss_opt = {
        let root = world.root.lock().expect("root");
        crate::combat::build_npc_from_template(
            &root,
            &world.npc_templates,
            new_id,
            role.world,
            tpl_id,
            lv,
            sx,
            sy,
            name.clone(),
            1,
        )
    };
    let Some(mut boss) = boss_opt else {
        return "msg Không tạo được trùm bãi.\n".to_string();
    };
    boss.revive_ticks = DEV_NO_REVIVE_TICKS;
    world.npcs.lock().expect("npcs").push(boss);
    let mut out = format!("msg Đã gọi trùm bãi {name} (cấp {lv}).\n");
    out.push_str(&tt_mob_status(world, role.world));
    out
}

fn tt_mob_kill_all(role: &Role, world: &World) -> (String, Vec<String>) {
    let now = world.frames.load(Ordering::Relaxed);
    let mut killed = 0usize;
    let mut events = Vec::new();
    {
        let mut npcs = world.npcs.lock().expect("npcs");
        for npc in npcs.iter_mut() {
            if npc.world == role.world && npc.kind == 0 && !npc.state.is_dead() {
                npc.hp = 0;
                npc.aggro = None;
                npc.state = crate::combat::NpcState::Dead {
                    death_tick: now,
                    revive_at: now.saturating_add(npc.revive_ticks),
                };
                events.push(format!("kill {} 0\n", npc.id));
                killed += 1;
            }
        }
    }
    let mut out = format!("msg Đã giết {killed} quái trong bản đồ hiện tại.\n");
    out.push_str(&tt_mob_status(world, role.world));
    (out, events)
}

fn tt_mob_clear_all(role: &Role, world: &World) -> (String, Vec<String>) {
    let mut events = Vec::new();
    let removed = {
        let mut npcs = world.npcs.lock().expect("npcs");
        let before = npcs.len();
        npcs.retain(|npc| {
            if npc.world == role.world && npc.kind == 0 {
                events.push(format!("kill {} 0\n", npc.id));
                false
            } else {
                true
            }
        });
        before.saturating_sub(npcs.len())
    };
    let no_spawn = world
        .no_spawn_worlds
        .lock()
        .expect("no_spawn_worlds")
        .contains(&role.world);
    let mut out = format!(
        "msg Đã xóa {removed} quái chiến đấu{}.\n",
        if no_spawn { "" } else { " (NPC đối thoại được giữ nguyên)" }
    );
    out.push_str(&tt_mob_status(world, role.world));
    (out, events)
}

#[cfg(test)]
mod tests {
    use super::{set_admins, AdminCardModule, GOLD_SETS};
    use crate::listen::new_simbot_test_world;
    use crate::module::ServerModule;
    use jx_role::starter_role_data;

    #[test]
    fn gold_admin_menu_keeps_five_piece_dinh_quoc_only() {
        assert!(GOLD_SETS.iter().any(|&(_, id)| id == 33));
        assert!(!GOLD_SETS.iter().any(|&(_, id)| id == 32));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn on_enter_emits_admin_flag_for_real_players_only() {
        let host = crate::module::simbot::SimbotHost::from_config_path(
            std::env::temp_dir().join("jx-admin-flag-test-no-config.json"),
        );
        let world = new_simbot_test_world(host);
        set_admins(&world.modules, &["gm_acc"]);
        let module = AdminCardModule::default();
        let make_role = |acct: &str, is_simbot: bool| {
            let data = starter_role_data(acct, "Tester", 0, 0, world.spawn_world);
            let mut role = crate::listen::Role::from_role_data(
                &data,
                &world.player_tables,
                &world.item_catalog,
                &world.obstacles,
                (world.spawn_world, world.spawn_x, world.spawn_y),
            );
            role.is_simbot = is_simbot;
            role
        };

        let mut admin_role = make_role("gm_acc", false);
        assert!(!module.on_enter(&world, &mut admin_role, "gm_acc"));
        assert_eq!(admin_role.pending_events, vec!["admin_flag 1"]);

        let mut normal_role = make_role("player_acc", false);
        assert!(!module.on_enter(&world, &mut normal_role, "player_acc"));
        assert_eq!(normal_role.pending_events, vec!["admin_flag 0"]);

        let mut bot_role = make_role("simbot:1", true);
        assert!(!module.on_enter(&world, &mut bot_role, "simbot:1"));
        assert!(bot_role.pending_events.is_empty());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn switch_faction_and_reset_update_last_faction_999() {
        let host = crate::module::simbot::SimbotHost::from_config_path(
            std::env::temp_dir().join("jx-admin-last-faction-test-no-config.json"),
        );
        let world = new_simbot_test_world(host);
        let data = starter_role_data("gm_acc", "Tester", 0, 0, world.spawn_world);
        let mut role = crate::listen::Role::from_role_data(
            &data,
            &world.player_tables,
            &world.item_catalog,
            &world.obstacles,
            (world.spawn_world, world.spawn_x, world.spawn_y),
        );
        assert_eq!(role.stats.last_faction, -1);

        let (_, changed) = super::switch_faction_inner(&mut role, &world, 3, false);
        assert!(changed);
        assert_eq!(role.stats.last_faction, 3);

        let (_, changed) = super::reset_to_white(&mut role, &world);
        assert!(changed);
        assert_eq!(role.stats.last_faction, -1);
    }
}
