//! Raving Oni-Slave: "When Raving Oni-Slave enters the battlefield or leaves the battlefield, you lose 3 life if you
//! don't control a Demon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RavingOniSlave.RavingOniSlaveEffect", apply)];

/// Loses 3 life if the controller controls no Demon creature on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let has_demon = game.battlefield.iter().copied().any(|p| {
        game.obj(p).controller == you && game.has_type(p, CardType::Creature) && game.has_subtype(p, "Demon")
    });
    if !has_demon {
        lose_life_by(game, you, 3, Some(cx.source_id()), false);
    }
    Some(())
}
