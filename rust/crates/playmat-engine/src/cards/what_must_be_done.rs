//! What Must Be Done: "Release Juno -- Return target historic permanent card from your graveyard to the battlefield.
//! It enters with two additional +1/+1 counters on it if it's a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WhatMustBeDone.WhatMustBeDoneReplacementEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0 && matches!(cx.targets.first(), Some((Target::Obj(o), _)) if *o == id)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        if game.has_type(id, CardType::Creature) {
            add_counters_by(game, id, "+1/+1", 2, Some(cx.controller));
        }
        cx.set_left(game, 0);
    }
    false
}
