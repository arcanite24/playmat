//! Firestorm: "As an additional cost to cast this spell, discard X cards. Firestorm deals X damage to each of X
//! targets."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Firestorm.FirestormEffect", apply)];

/// Deals X damage to each legal target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    let src = cx.source_id();
    for ts in cx.legal {
        for t in ts {
            deal_damage(game, src, *t, amount, false);
        }
    }
    Some(())
}
