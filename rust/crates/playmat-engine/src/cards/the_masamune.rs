//! The Masamune: "Equipped creature has \"If a creature dying causes a triggered ability of this creature or an
//! emblem you own to trigger, that ability triggers an additional time.\""

use super::*;
use crate::state::TriggerCause;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TheMasamune.TheMasamuneEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

/// True when a creature dying causes a triggered ability of the equipped creature (source) or an emblem its
/// controller owns to trigger.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let died_creature = match game.trigger_cause {
        Some(TriggerCause::Died(id)) => {
            game.has_type(id, CardType::Creature)
                || game
                    .watch
                    .left_battlefield
                    .iter()
                    .rev()
                    .find(|l| l.id == id)
                    .is_some_and(|l| l.creature)
        }
        _ => false,
    };
    if !died_creature {
        return false;
    }
    let Some(src) = ev.source else { return false };
    src == cx.source
        || (game.command.contains(&src) && game.obj(src).owner == cx.controller)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
