//! Glimpse of Nature: "Whenever you cast a creature spell this turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GlimpseOfNature.GlimpseOfNatureTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_SPELL_A_CREATURE, false)",
    any_batch,
)];
