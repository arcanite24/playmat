//! `AdditionalTriggersAttackingReplacementEffect(onlyControlled)`: "If a creature [you control]
//! attacking causes a triggered ability of a permanent you control to trigger, that ability triggers
//! an additional time" (Wulfgar of Icewind Dale with `true`; Isshin and Windcrag Siege keep their
//! own card-specific handlers for `false`).

use super::*;
use crate::state::{TriggerCause, Zone};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AdditionalTriggersAttackingReplacementEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)
.args(&["bool"])];

/// Triggered by attackers being declared (only `cx.controller`'s attackers when `args[0]` is `true`),
/// for a triggered ability whose source is a permanent `cx.controller` controls.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !matches!(game.trigger_cause, Some(TriggerCause::Attacked)) {
        return false;
    }
    if cx.arg_bool(0) && game.active != Some(cx.controller) {
        return false;
    }
    ev.source.is_some_and(|s| {
        game.obj(s).zone == Zone::Battlefield && game.obj(s).controller == cx.controller
    })
}

fn replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
