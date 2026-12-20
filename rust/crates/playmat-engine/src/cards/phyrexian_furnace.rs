//! Phyrexian Furnace: "{T}: Exile the bottom card of target player's graveyard. {1}, Sacrifice Phyrexian Furnace:
//! Exile target card from a graveyard. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhyrexianFurnace.PhyrexianFurnaceEffect", apply)];

/// Exiles the bottom (oldest) card of target player's graveyard, if any.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    if let Some(bottom) = game.player(player).graveyard.first().copied() {
        game.move_to(bottom, Zone::Exile);
    }
    Some(())
}
