//! Rug of Smothering: "Flying. Whenever a player casts a spell, they lose 1 life for each spell they've cast this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RugOfSmothering.RugOfSmotheringEffect", apply)];

/// Makes the spell's controller lose 1 life for each spell they have cast this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let count = game.player(player).spells_cast as i32;
    if count > 0 {
        lose_life_by(game, player, count, Some(cx.source_id()), false);
    }
    Some(())
}
