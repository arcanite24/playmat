//! DestroyAllControlledTargetEffect: destroys all permanents matching `filter` controlled by target player.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DestroyAllControlledTargetEffect", apply).args(&["filter"]),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let src = cx.source_id();

    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == target
                && !game.obj(id).phased_out
                && game.filter_matches(filter, target, Some(src), id)
        })
        .collect();

    for id in to_destroy {
        destroy(game, id);
    }

    Some(())
}
