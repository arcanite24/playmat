//! `ExileAllEffect(filter, forSource)`: exile all permanents matching `filter`, optionally linked to the source's
//! exile zone when `forSource` is true (Wall of Nets).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExileAllEffect", apply).args(&["filter", "bool"]),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let for_source = cx.args.get(1).is_some_and(|s| s == "true");
    let targets = matching(game, filter, you, cx.source_id());
    for o in targets {
        game.move_to(o, Zone::Exile);
        if for_source && game.obj(o).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, o));
            game.obj_mut(o).exiled_with = Some(cx.source);
        }
    }
    Some(())
}
