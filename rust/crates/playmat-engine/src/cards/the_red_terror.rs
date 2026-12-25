//! The Red Terror: "Advanced Species: Whenever a red source you control deals damage to one or more permanents
//! and/or players, put a +1/+1 counter on The Red Terror."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheRedTerror.TheRedTerrorTrigger",
    "new DealsDamageToAnyTriggeredAbility(Zone.BATTLEFIELD, new AddCountersSourceEffect(CounterType.P1P1.createInstance(1)), new FilterObject(), SetTargetPointer.PERMANENT, false, false)",
    red_source_you_control,
)];

/// `DAMAGED_BATCH_BY_SOURCE`: a red object (permanent or spell) you control dealt damage in this batch (`t.x > 0`).
/// There is no intervening "if" clause, so skip re-checking when the ability resolves.
fn red_source_you_control(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    if t.x <= 0 {
        return false;
    }
    let Some(Target::Obj(source)) = t.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let o = game.obj(source);
    let source_controller = match o.zone {
        Zone::Stack => game
            .stack
            .iter()
            .rev()
            .find(|i| i.card == source && i.ability.is_none())
            .map_or(o.controller, |i| i.controller),
        _ => o.controller,
    };
    let is_red = if matches!(o.zone, Zone::Battlefield | Zone::Stack) {
        game.colors(source).contains(&Color::R)
    } else if let Some(lki) = o.lki_def.as_ref() {
        lki.colors.contains(&Color::R)
    } else {
        game.colors(source).contains(&Color::R)
    };
    source_controller == t.controller && is_red
}
