//! Soul Rend: "Destroy target creature if it's white. A creature destroyed this way can't be regenerated. Draw a card
//! at the beginning of the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulRend.SoulRendEffect", apply)];

/// Destroys the targeted creature without allowing regeneration if it is white.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield && game.colors(perm).contains(&Color::W) {
        destroy_with(game, perm, false);
    }
    Some(())
}
