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
    "Bán {item} giá {price} lượng, ai cần pm nhé!",
    "Xả kho {item} chỉ {price}, giao dịch tại Ba Lăng Huyện!",
    "Còn dư {item} ngon, để lại {price} lượng cho anh em!",
];

const BUY_TEMPLATES: &[&str] = &[
    "Cần mua {item} SLL, ai bán pm mình!",
    "Thu mua {item} giá cao {price}, pm gấp!",
    "Ai có {item} không, mình mua ngay!",
];

const BARGAIN_TEMPLATES: &[&str] = &[
    "Bớt chút đi bạn ơi, {price} được không?",
    "Mình chỉ còn {price} thôi, bán rẻ cho anh em đi!",
    "Chốt nhanh {price} nhé, khỏi mất thời gian!",
];

const STALL_TEMPLATES: &[&str] = &[
    "Bán đồ ngon giá mềm, ghé xem nhé!",
    "Thanh lý nghỉ game, trả giá thoải mái!",
    "Đồ train giá hạt dẻ, mua nhanh kẻo hết!",
];

const SCAM_TEMPLATES: &[&str] = &[
    "Ui nhầm tiền rồi! {player} lừa đảo nha anh em!",
    "Cẩn thận {player}, giao dịch bỏ sai tiền!",
    "Thôi coi như học phí, lần sau đừng hòng giao dịch nữa {player}!",
];

const TEAM_TEMPLATES: &[&str] = &[
    "Ai pt train {map} không? Mình có buff!",
    "Thiếu người pt đi train, pm vào đội nhé!",
    "Cho mình xin 1 slot pt {map} với!",
];

const BOSS_TEMPLATES: &[&str] = &[
    "Boss Hoàng Kim ra ở {map} rồi, anh em tập trung!",
    "Lập team săn Boss {map} ngay, có Nga Mi buff!",
    "Ai đi săn Boss {map} thì pm vào pt!",
];

const TONGKIM_TEMPLATES: &[&str] = &[
    "Báo danh Tống Kim đi anh em, phe mình đang thiếu người!",
    "Chuẩn bị chiến trường Tống Kim nào!",
    "Ae cấp cao vào Tống Kim góp vui đi!",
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
            item: "Nhẫn Kháng",
            price: "50000",
            player: "Acc1",
            map: "Lâm An",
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

    #[test]
    fn every_template_is_vietnamese_with_diacritics() {
        let pools = [
            SELL_TEMPLATES,
            BUY_TEMPLATES,
            BARGAIN_TEMPLATES,
            STALL_TEMPLATES,
            SCAM_TEMPLATES,
            TEAM_TEMPLATES,
            BOSS_TEMPLATES,
            TONGKIM_TEMPLATES,
        ];
        for line in pools.into_iter().flatten() {
            assert!(!line.is_ascii(), "no diacritics: {line}");
        }
        assert!(!crate::pick_greeting(&[], 0).is_ascii());
    }
}
