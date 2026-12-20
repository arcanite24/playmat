//! Soul Reap: "Destroy target nongreen creature. Its controller loses 3 life if you've cast another black spell this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulReap.SoulReapEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    let ctrl = game.obj(creature).controller;
    destroy(game, creature);
    let cast_another_black = game
        .watch
        .spells
        .iter()
        .any(|s| s.caster == you && s.card != src && game.colors(s.card).contains(&Color::B));
    if cast_another_black {
        lose_life(game, ctrl, 3);
    }
    Some(())
}
