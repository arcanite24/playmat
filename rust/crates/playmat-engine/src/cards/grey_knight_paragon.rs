//! Grey Knight Paragon: "Flash. Rites of Banishment -- When Grey Knight Paragon enters the battlefield, destroy
//! target attacking creature. If that creature is a Demon, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GreyKnightParagon.GreyKnightParagonEffect", apply)];

/// Exiles target attacking creature if it is a Demon, otherwise destroys it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    if game.has_subtype(target, "Demon") {
        game.move_to(target, Zone::Exile);
    } else {
        destroy(game, target);
    }
    Some(())
}
