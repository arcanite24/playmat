//! Rooting Kavu: "When Rooting Kavu dies, you may exile it. If you do, shuffle all creature cards from your graveyard
//! into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RootingKavu.RootingKavuEffect", apply)];

/// Moves all creature cards from your graveyard on top of your library and shuffles it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    for c in creatures {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
