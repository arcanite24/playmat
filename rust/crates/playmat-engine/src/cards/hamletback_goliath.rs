//! Hamletback Goliath: "Whenever another creature enters the battlefield, you may put X +1/+1 counters on
//! Hamletback Goliath, where X is that creature's power."
//! (`HamletbackGoliathTriggeredAbility`, `HamletbackGoliathEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "HamletbackGoliath.HamletbackGoliathTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new HamletbackGoliathEffect(), StaticFilters.FILTER_ANOTHER_CREATURE, true, SetTargetPointer.PERMANENT)",
        any_batch,
    ),
    Handler::effect("HamletbackGoliath.HamletbackGoliathEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(entering) = cx.obj(0) else { return Some(()) };
    let power = game.power_toughness(entering).0;
    if power > 0 {
        add_counters_by(game, cx.source_id(), "+1/+1", power, Some(cx.controller()));
    }
    Some(())
}
