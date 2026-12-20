//! Rosie Cotton of South Lane: "When Rosie Cotton of South Lane enters the battlefield, create a Food token. Whenever
//! you create a token, put a +1/+1 counter on target creature you control other than Rosie."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RosieCottonOfSouthLane.RosieCottonOfSouthLaneTriggeredAbility",
    "new TokenCreatedTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_PERMANENT_TOKEN, TargetController.YOU)",
    any_batch,
)];
