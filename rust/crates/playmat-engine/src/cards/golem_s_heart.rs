//! Golem's Heart: "Whenever a player casts an artifact spell, you may gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GolemsHeart.GolemsHeartAbility",
    "new SpellCastAllTriggeredAbility(new GainLifeEffect(1), StaticFilters.FILTER_SPELL_AN_ARTIFACT, true)",
    any_batch,
)];
