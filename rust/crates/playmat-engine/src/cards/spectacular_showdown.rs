//! Spectacular Showdown: "Put a double strike counter on target creature, then goad each creature that had a double
//! strike counter put on it this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpectacularShowdown.SpectacularShowdownEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for p in cx.objs(0) {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        if add_counters_by(game, p, "double strike", 1, Some(you)) > 0 {
            let zcc = game.obj(p).zcc;
            game.goaded.push((p, zcc, you));
        }
    }
    Some(())
}
