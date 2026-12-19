//! Identity Crisis: "Exile all cards from target player's hand and graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IdentityCrisis.IdentityCrisisEffect", apply)];

/// Exiles every card in the target player's hand and graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let mut cards = game.player(player).hand.clone();
    cards.extend(game.player(player).graveyard.iter().copied());
    for c in cards {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
