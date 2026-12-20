//! Faithbound Judge // Sinner's Judgment:
//! Back: "Enchant player. At the beginning of your upkeep, put a judgment counter on Sinner's Judgment. Then if there
//! are three or more judgment counters on it, enchanted player loses the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaithboundJudge.SinnersJudgmentEffect", apply)];

/// Reads the judgment counters and enchanted player from the Aura (or its last known information if it left the
/// battlefield). If it had three or more judgment counters, the enchanted player loses unless they can't lose.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let (count, player) = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        (src.counter("judgment"), src.attached_to_player)
    } else {
        let count: i32 = src.lki_counters.iter().filter(|(k, _)| k == "judgment").map(|(_, n)| *n).sum();
        (count, src.lki_attached_to_player)
    };
    if count < 3 {
        return Some(());
    }
    let Some(p) = player else { return Some(()) };
    if game.player(p).lost || game.player(p).won || game.over || cant_lose_or_win(game, p, false) {
        return Some(());
    }
    game.player_mut(p).lost = true;
    if log::kept(game) {
        let line = format!("{} has lost the game", log::player(p));
        log::inform(game, line);
    }
    Some(())
}
