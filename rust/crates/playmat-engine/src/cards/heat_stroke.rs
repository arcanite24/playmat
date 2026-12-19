//! Heat Stroke: "At end of combat, destroy each creature that blocked or was blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeatStroke.HeatStrokeEffect", apply)];

/// Destroys every active creature on the battlefield that blocked or was blocked this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut to_destroy: Vec<ObjId> = Vec::new();
    let mut add = |game: &Game, id: ObjId, zcc: u32| {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield
            && o.zcc == zcc
            && !o.phased_out
            && game.has_type(id, CardType::Creature)
            && !to_destroy.contains(&id)
        {
            to_destroy.push(id);
        }
    };
    for &(b, zb) in &game.watch.blocked {
        add(game, b, zb);
    }
    for &(_blocker, (a, za)) in &game.watch.blocks {
        add(game, a, za);
    }
    for id in to_destroy {
        if game.obj(id).zone == Zone::Battlefield {
            destroy(game, id);
        }
    }
    Some(())
}
