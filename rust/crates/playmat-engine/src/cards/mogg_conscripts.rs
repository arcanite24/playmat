//! Mogg Conscripts: "Mogg Conscripts can't attack unless you've cast a creature spell this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("MoggConscripts.MoggConscriptsEffect", applies, &[Restrict::CantAttack(always)])];

/// The Conscripts itself, while you haven't cast a creature spell this turn (`PlayerCastCreatureWatcher`)
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && !game.watch.spells.iter().any(|s| s.caster == cx.controller && s.creature)
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
