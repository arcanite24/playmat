//! Norin the Wary: "When a player casts a spell or a creature attacks, exile Norin the Wary. Return it to the
//! battlefield under its owner's control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NorinTheWary.NorinTheWaryTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new ExileReturnBattlefieldOwnerNextEndStepSourceEffect(), new SpellCastAllTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false), new AttacksAllTriggeredAbility(null, false))",
    any_batch,
)];
