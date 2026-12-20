//! Ingenious Artillerist: "Whenever one or more artifacts you control enter, Ingenious Artillerist deals that much
//! damage to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "IngeniousArtillerist.IngeniousArtilleristTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new DamagePlayersEffect(Outcome.Benefit, SavedDamageValue.MANY, TargetController.OPPONENT), null, Zone.BATTLEFIELD, StaticFilters.FILTER_PERMANENT_ARTIFACT, TargetController.YOU, false)",
    any_batch,
)];
