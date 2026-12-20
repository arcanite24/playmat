//! Bebop, Skull & Crossbones: "Whenever Bebop deals combat damage to a player, you may draw X cards, where X is the
//! number of counters on Bebop. If you do, you lose X life."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BebopSkullAndCrossbones.BebopSkullAndCrossbonesEffect", apply)];

/// Counts all counters on Bebop (using LKI counters if it left the battlefield), offers the optional draw, and makes
/// the controller lose that much life if at least one card was drawn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let counters = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        &src.counters
    } else {
        &src.lki_counters
    };
    let count: i32 = counters.iter().map(|(_, n)| *n).sum();
    if count < 1 {
        return Some(());
    }
    let word = if count == 1 { "a".to_string() } else { log::number(count as usize) };
    let msg = format!("Draw {} card{}?", word, if count > 1 { "s" } else { "" });
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let drawn_before = game.player(you).drawn;
    dredge_or_draw(game, d, you, count as usize);
    if d.stopped() {
        return None;
    }
    if game.player(you).drawn > drawn_before {
        lose_life(game, you, count);
    }
    Some(())
}
