//! Argent Dais: "Argent Dais enters with two oil counters on it. Whenever two or more creatures attack, put an oil
//! counter on Argent Dais. {2}, {T}, Remove two oil counters from Argent Dais: Exile another target nonland permanent.
//! Its controller draws two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ArgentDais.ArgentDaisTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new AddCountersSourceEffect(CounterType.OIL.createInstance()), 2)",
    any_batch,
)];
