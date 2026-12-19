//! Overwhelming Forces: "Destroy all creatures target opponent controls. Draw a card for each creature destroyed this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OverwhelmingForces.OverwhelmingForcesEffect", apply)];

/// Destroys all creatures controlled by the targeted opponent and draws a card for each creature destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let targets: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
        })
        .map(|p| (p, game.obj(p).zcc))
        .collect();
    let mut destroyed = 0usize;
    for (p, zcc) in targets {
        if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 {
        draw(game, cx.controller(), destroyed);
    }
    Some(())
}
