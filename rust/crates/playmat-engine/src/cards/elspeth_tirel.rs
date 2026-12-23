//! Elspeth Tirel: "+2: You gain 1 life for each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ElspethTirel.ElspethTirelFirstEffect", apply),
    Handler::effect("ElspethTirel.ElspethTirelThirdEffect", ultimate),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .filter(|p| {
            game.obj(**p).controller == controller && !game.obj(**p).phased_out && game.has_type(**p, CardType::Creature)
        })
        .count() as i32;
    if amount > 0 {
        gain_life(game, controller, amount);
    }
    Some(())
}

/// Destroys all other nonland, nontoken permanents.
fn ultimate(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && !game.obj(id).token && !game.has_type(id, CardType::Land))
        .collect();
    for id in targets {
        if game.obj(id).zone == Zone::Battlefield {
            destroy(game, id);
        }
    }
    Some(())
}
