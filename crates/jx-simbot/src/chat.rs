//! Lightweight Vietnamese template chat engine for simbots (zero LLM/HTTP).

/// Social context for picking a Vietnamese template line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatContext {
    Sell,
    Buy,
    Bargain,
    StallGreeting,
    Scammed,
    TeamInvite,
    BossCall,
    TongKim,
}

/// Optional placeholders injected into template lines.
#[derive(Clone, Debug, Default)]
pub struct ChatVars<'a> {
    pub item: &'a str,
    pub price: &'a str,
    pub player: &'a str,
    pub map: &'a str,
}

const SELL_TEMPLATES: &[&str] = &[
    "Ban {item} gia {price} luong, ai can pm nhe!",
    "Xa kho {item} chi {price}, giao dich tai Ba Lang Huyen!",
    "Con du {item} ngon, de lai {price} luong cho anh em!",
];

const BUY_TEMPLATES: &[&str] = &[
    "Can mua {item} SLL, ai ban pm minh!",
    "Thu mua {item} gia cao {price}, pm gap!",
    "Ai co {item} khong, minh mua ngay!",
];

const BARGAIN_TEMPLATES: &[&str] = &[
    "Bot chut di ban oi, {price} duoc khong?",
    "Minh chi con {price} thoi, ban re cho anh em di!",
    "Chot nhanh {price} nhe, khoi mat thoi gian!",
];

const STALL_TEMPLATES: &[&str] = &[
    "Ban do ngon gia mem, ghe xem nhe!",
    "Thanh ly nghi game, tra gia thoai mai!",
    "Do train gia hat de, mua nhanh keon het!",
];

const SCAM_TEMPLATES: &[&str] = &[
    "Ui nham tien roi! {player} lua dao nha anh em!",
    "Can than {player}, giao dich bo sai tien!",
    "Thoi coi nhu hoc phi, lan sau dung hong giao dich nua {player}!",
];

const TEAM_TEMPLATES: &[&str] = &[
    "Ai pt train {map} khong? Minh co buff!",
    "Thieu nguoi pt di train, pm vao doi nhe!",
    "Cho minh xin 1 slot pt {map} voi!",
];

const BOSS_TEMPLATES: &[&str] = &[
    "Boss Hoang Kim ra o {map} roi, anh em tap trung!",
    "Lap team san Boss {map} ngay, co Nga Mi buff!",
    "Ai di san Boss {map} thi pm vao pt!",
];

const TONGKIM_TEMPLATES: &[&str] = &[
    "Bao danh Tong Kim di anh em, phe minh dang thieu nguoi!",
    "Chuan bi chien truong Tong Kim nao!",
    "Ae cap cao vao Tong Kim gop vui di!",
];

/// Stateful template picker with per-bot cooldown and rotation anti-repeat.
#[derive(Clone, Debug)]
pub struct TemplateChatEngine {
    pub cooldown_ticks: u64,
    cursor: usize,
}

impl Default for TemplateChatEngine {
    fn default() -> Self {
        Self {
            cooldown_ticks: 18 * 20, // 20 seconds at 18 Hz
            cursor: 0,
        }
    }
}

impl TemplateChatEngine {
    pub fn new(cooldown_ticks: u64) -> Self {
        Self {
            cooldown_ticks,
            cursor: 0,
        }
    }

    /// Generate a line if the bot's cooldown has elapsed.
    pub fn try_say(
        &mut self,
        ctx: ChatContext,
        vars: &ChatVars<'_>,
        now_tick: u64,
        last_chat_tick: u64,
        seed: u32,
    ) -> Option<String> {
        if last_chat_tick > 0 && now_tick.saturating_sub(last_chat_tick) < self.cooldown_ticks {
            return None;
        }
        let line = self.render(ctx, vars, seed);
        self.cursor = self.cursor.wrapping_add(1);
        Some(line)
    }

    /// Render a Vietnamese template line immediately (ignoring cooldown).
    pub fn render(&self, ctx: ChatContext, vars: &ChatVars<'_>, seed: u32) -> String {
        let pool = match ctx {
            ChatContext::Sell => SELL_TEMPLATES,
            ChatContext::Buy => BUY_TEMPLATES,
            ChatContext::Bargain => BARGAIN_TEMPLATES,
            ChatContext::StallGreeting => STALL_TEMPLATES,
            ChatContext::Scammed => SCAM_TEMPLATES,
            ChatContext::TeamInvite => TEAM_TEMPLATES,
            ChatContext::BossCall => BOSS_TEMPLATES,
            ChatContext::TongKim => TONGKIM_TEMPLATES,
        };
        let idx = (self.cursor.wrapping_add(seed as usize)) % pool.len();
        pool[idx]
            .replace("{item}", vars.item)
            .replace("{price}", vars.price)
            .replace("{player}", vars.player)
            .replace("{map}", vars.map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_contexts_render_non_empty_vietnamese_and_respect_cooldown() {
        let mut engine = TemplateChatEngine::new(360);
        let vars = ChatVars {
            item: "Nhan Khang",
            price: "50000",
            player: "Acc1",
            map: "Lam An",
        };
        let all = [
            ChatContext::Sell,
            ChatContext::Buy,
            ChatContext::Bargain,
            ChatContext::StallGreeting,
            ChatContext::Scammed,
            ChatContext::TeamInvite,
            ChatContext::BossCall,
            ChatContext::TongKim,
        ];
        for ctx in all {
            let line = engine.render(ctx, &vars, 1);
            assert!(!line.is_empty());
            assert!(!line.contains('{'));
            assert!(!line.contains('–'));
        }

        let first = engine.try_say(ChatContext::Sell, &vars, 500, 0, 0);
        assert!(first.is_some());
        let spam = engine.try_say(ChatContext::Sell, &vars, 600, 500, 0);
        assert!(spam.is_none());
        let second = engine.try_say(ChatContext::Sell, &vars, 860, 500, 0);
        assert!(second.is_some());
        assert_ne!(first, second);
    }
}
