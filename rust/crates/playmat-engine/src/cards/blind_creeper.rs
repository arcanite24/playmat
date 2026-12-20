//! Blind Creeper: "Whenever a player casts a spell, Blind Creeper gets -1/-1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BlindCreeper.BlindCreeperAbility",
    "new SpellCastAllTriggeredAbility(new BoostSourceEffect(-1, -1, Duration.EndOfTurn), StaticFilters.FILTER_SPELL_A, false)",
    any_batch,
)];
