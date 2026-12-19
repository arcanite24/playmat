//! Release to Memory: "Exile target opponent's graveyard. For each creature card exiled this way, create a 1/1
//! colorless Spirit creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ReleaseToMemory.ReleaseToMemoryEffect", apply).tokens(&["SpiritToken"])];

/// Counts creature cards in target opponent's graveyard, exiles that graveyard, and creates that many 1/1 colorless
/// Spirit tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let gy = game.player(opp).graveyard.clone();
    let creatures = gy.iter().filter(|&&c| game.obj(c).is(CardType::Creature)).count() as i32;
    for c in gy {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    if creatures > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], creatures);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
