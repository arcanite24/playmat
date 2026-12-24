//! Precipice of Mortis: "If a Jedi entering or leaving the battlefield causes a triggered ability of a permanent
//! you control to trigger, that ability triggers an additional time."

use super::*;
use crate::state::TriggerCause;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PrecipiceOfMortis.PrecipiceOfMortisEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

fn is_jedi(game: &Game, id: ObjId, left: bool) -> bool {
    if !left {
        return game.has_subtype(id, "Jedi");
    }
    game.has_subtype(id, "Jedi")
        || game
            .watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == id)
            .is_some_and(|l| l.subtypes.iter().any(|s| s == "Jedi"))
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || !ev.source.is_some_and(|s| game.obj(s).zone == Zone::Battlefield) {
        return false;
    }
    match game.trigger_cause {
        Some(TriggerCause::Entered(id)) => is_jedi(game, id, false),
        Some(TriggerCause::Died(id) | TriggerCause::Left(id)) => is_jedi(game, id, true),
        _ => false,
    }
}

fn replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
