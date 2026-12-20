//! `ShuffleLibraryTargetEffect()`: "target player shuffles their library"
//! (Boggart Forager, Lantern of Insight, Soldier of Fortune).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShuffleLibraryTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let mut library = game.player(player).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(player).library = library;
    Some(())
}
