//! Origin of Thor: "I -- You may discard a card. If you do, draw two cards.
//! II -- Whenever you cast a spell this turn, put a +1/+1 counter on target creature you control.
//! III -- Target creature you control deals damage equal to its power to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OriginOfThor.OriginOfThorDelayedTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), false)",
    any_batch,
)];
