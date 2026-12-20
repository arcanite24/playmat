//! `SacrificeTargetEffect`: each targeted permanent's controller sacrifices it.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SacrificeTargetEffect", apply).args(&["text", "one_of:source.getControllerId()|controller.getId()"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let only_controller = cx.args.len() >= 2;
    let controller = cx.controller();
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Battlefield && (!only_controller || game.obj(o).controller == controller) {
            sacrifice(game, o);
        }
    }
    Some(())
}
