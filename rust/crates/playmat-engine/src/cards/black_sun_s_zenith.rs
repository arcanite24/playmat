//! Black Sun's Zenith: "Put X -1/-1 counters on each creature. Shuffle Black Sun's Zenith into its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlackSunsZenith.BlackSunsZenithEffect", apply)];

/// Puts X -1/-1 counters on each creature currently on the battlefield
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let you = cx.controller();
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Creature)).collect();
    for o in creatures {
        put_counters(game, o, "-1/-1", amount, you);
    }
    Some(())
}
