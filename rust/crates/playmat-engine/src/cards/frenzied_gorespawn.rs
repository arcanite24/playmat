//! Frenzied Gorespawn: "When Frenzied Gorespawn enters, for each opponent, goad target creature that player controls.
//! Whenever one or more creatures attack one of your opponents, those creatures gain menace until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FrenziedGorespawn.FrenziedGorespawnTriggeredAbility",
    "new AttacksPlayerWithCreaturesTriggeredAbility(new GainAbilityTargetEffect(new MenaceAbility(false), Duration.EndOfTurn).setText(\"those creatures gain menace until end of turn\"), 1, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, true)",
    any_batch,
)];
