//! Cragganwick Cremator: "When Cragganwick Cremator enters the battlefield, discard a card at random. If you discard
//! a creature card this way, Cragganwick Cremator deals damage equal to that card's power to target player or
//! planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CragganwickCremator.CragganwickCrematorEffect", apply)];

/// Discards a card at random; if it is a creature card, deals damage equal to its power to the target player or
/// planeswalker.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let discarded = discard_at_random(game, cx.controller(), 1);
    let Some(&card) = discarded.first() else {
        return Some(());
    };
    if game.obj(card).is(CardType::Creature) {
        let dmg = game.obj(card).def.power;
        if dmg > 0 {
            let Some(target) = cx.target(0) else {
                return Some(());
            };
            deal_damage(game, cx.source_id(), target, dmg, false);
        }
    }
    Some(())
}
