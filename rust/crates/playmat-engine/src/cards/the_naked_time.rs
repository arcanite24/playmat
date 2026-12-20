//! The Naked Time: "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)
//! I: Search your library for a basic Mountain card, put it onto the battlefield tapped, then shuffle.
//! II: Whenever a creature you control enters this turn, put a +1/+1 counter on it and it gains haste until end of
//! turn.
//! III: Sacrifice a land."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TheNakedTime.TheNakedTimeTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new TheNakedTimeEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PERMANENT)",
        any_batch,
    ),
    Handler::effect("TheNakedTime.TheNakedTimeEffect", apply).effects(&[
        "new AddCountersTargetEffect(CounterType.P1P1.createInstance())",
        "new GainAbilityTargetEffect(HasteAbility.getInstance(), Duration.EndOfTurn)",
    ]),
];

/// Puts a +1/+1 counter on the entering creature and grants it haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, cx.effects);
    Some(())
}
