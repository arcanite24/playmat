//! Bone Dancer: "Whenever this creature attacks and isn't blocked, you may put the top creature card of defending
//! player's graveyard onto the battlefield under your control. If you do, this creature assigns no combat damage this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoneDancer.BoneDancerEffect", apply)];

/// Puts the top (last) creature card of the defending player's graveyard onto the battlefield under the controller's
/// control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defending) = cx.player(0) else {
        return Some(());
    };
    let top = game
        .player(defending)
        .graveyard
        .iter()
        .copied()
        .rfind(|&c| game.has_type(c, CardType::Creature));
    if let Some(card) = top {
        put_onto_battlefield(game, d, card, cx.controller());
    }
    Some(())
}
