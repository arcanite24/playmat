//! Ceaseless Conflict: "Destroy all creatures. Then create a 3/2 red and white Spirit creature token for each nontoken
//! creature you controlled that was destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CeaselessConflict.CeaselessConflictEffect", apply).tokens(&["Spirit32Token"])];

/// Destroys all active creatures, then creates a 3/2 red and white Spirit token for each nontoken creature the
/// controller controlled that was destroyed this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature))
        .collect();
    let mut count = 0;
    for p in creatures {
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out {
            continue;
        }
        let zcc = game.obj(p).zcc;
        let is_token = game.obj(p).token;
        let ctrl = game.obj(p).controller;
        destroy(game, p);
        let destroyed = game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc;
        if destroyed && ctrl == controller && !is_token {
            count += 1;
        }
    }
    if count > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], count);
    }
    Some(())
}
