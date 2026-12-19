//! Repopulate: "Shuffle all creature cards from target player's graveyard into that player's library. Cycling {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Repopulate.RepopulateEffect", apply)];

/// Moves all creature cards from target player's graveyard to the top of their library and shuffles if any moved.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .player(player)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    for c in creatures {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(player).library = library;
    Some(())
}
