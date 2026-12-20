//! Cloakwood Swarmkeeper: "Gathered Swarm: Whenever one or more tokens you control enter, put a +1/+1 counter on
//! Cloakwood Swarmkeeper."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CloakwoodSwarmkeeper.CloakwoodSwarmkeeperTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), null, Zone.BATTLEFIELD, StaticFilters.FILTER_PERMANENT_TOKEN, TargetController.YOU, false)",
    any_batch,
)];
