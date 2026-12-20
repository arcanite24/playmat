//! Impulsive Wager: "As an additional cost to cast this spell, discard a card at random. If the discarded card was a
//! nonland card, draw two cards. Otherwise, put a bounty counter on target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImpulsiveWager.ImpulsiveWagerEffect", apply)];

/// Checks the card discarded as the additional cost: a single land puts a bounty counter on the target creature,
/// otherwise the controller draws two cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let discarded = &cx.item.cost_discarded;
    if discarded.len() == 1 && game.has_type(discarded[0], CardType::Land) {
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                add_counters_by(game, target, "bounty", 1, Some(cx.controller()));
            }
        }
    } else {
        draw(game, cx.controller(), 2);
    }
    Some(())
}
