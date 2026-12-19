//! Emissary of Hope: "Whenever Emissary of Hope deals combat damage to a player, you gain 1 life for each artifact
//! that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmissaryOfHope.EmissaryOfHopeEffect", apply)];

/// Gains 1 life for each artifact controlled by the damaged player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let amount = game
        .battlefield
        .iter()
        .filter(|&&b| !game.obj(b).phased_out && game.obj(b).controller == p && game.has_type(b, CardType::Artifact))
        .count() as i32;
    if amount > 0 {
        gain_life(game, cx.controller(), amount);
    }
    Some(())
}
