//! Urza's Chalice: "Whenever a player casts an artifact spell, you may pay {1}. If you do, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "UrzasChalice.UrzasChaliceAbility",
    "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new GainLifeEffect(1), new GenericManaCost(1)), StaticFilters.FILTER_SPELL_AN_ARTIFACT, false)",
    any_batch,
)];
