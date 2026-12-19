//! Takenuma Bleeder: "Whenever Takenuma Bleeder attacks or blocks, you lose 1 life if you don't control a Demon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TakenumaBleeder.TakenumaBleederEffect", apply)];

/// Causes the controller to lose 1 life if they do not control a Demon creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let controls_demon = game.battlefield.iter().any(|&p| {
        let o = game.obj(p);
        !o.phased_out
            && o.controller == you
            && game.has_type(p, CardType::Creature)
            && game.has_subtype(p, "Demon")
    });
    if !controls_demon {
        lose_life_by(game, you, 1, Some(cx.source_id()), false);
    }
    Some(())
}
