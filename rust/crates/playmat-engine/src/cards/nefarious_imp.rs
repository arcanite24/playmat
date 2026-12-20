//! Nefarious Imp: "Flying. Whenever one or more permanents you control leave the battlefield, scry 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NefariousImp.NefariousImpTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new ScryEffect(1), Zone.BATTLEFIELD, null, StaticFilters.FILTER_PERMANENT, TargetController.YOU, false)",
    any_batch,
)];
