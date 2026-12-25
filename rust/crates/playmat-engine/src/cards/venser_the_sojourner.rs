//! Venser, the Sojourner: "-8: You get an emblem with 'Whenever you cast a spell, exile target permanent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VenserTheSojournerEmblem.VenserTheSojournerSpellCastTriggeredAbility",
    "new SpellCastControllerTriggeredAbility($0, StaticFilters.FILTER_SPELL_A, $1)",
    any_batch,
)];
