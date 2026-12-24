//! Gandalf the White: artifact or legendary permanents cause an extra trigger when they enter or leave.

use super::*;
use crate::state::{TriggerCause, Zone};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GandalfTheWhite.GandalfTheWhiteDoublingEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, event: &Event) -> bool {
    if event.player != cx.controller {
        return false;
    }
    let Some(trigger_source) = event.source else { return false };
    let trigger = game.obj(trigger_source);
    if trigger.controller != cx.controller
        || (trigger.zone != Zone::Battlefield && !game.lookback.contains(&trigger_source))
    {
        return false;
    }
    let caused_by = match game.trigger_cause {
        Some(TriggerCause::Entered(id)) | Some(TriggerCause::Left(id)) => id,
        _ => return false,
    };
    game.has_type(caused_by, CardType::Artifact) || game.has_supertype(caused_by, "LEGENDARY")
}

fn replace(_: &mut Game, _: &StaticCx, _: &mut Event) -> bool {
    false
}
