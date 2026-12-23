//! Electropotence: "Whenever a creature you control enters, you may pay {2}{R}. If you do, that creature deals damage
//! equal to its power to any target."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Electropotence.ElectropotenceTriggeredAbility",
        "new EntersBattlefieldControlledTriggeredAbility(new ElectropotenceEffect(), StaticFilters.FILTER_PERMANENT_CREATURE)",
        any_batch,
    ),
    Handler::effect("Electropotence.ElectropotenceEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.item.entering else {
        return Some(());
    };
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {2}{R} to do the damage?")? {
        return Some(());
    }
    let mut cost = ManaCost { generic: 2, ..ManaCost::default() };
    cost.colored[Color::R.index()] = 1;
    let paid = pay_mana(game, d, you, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    let amount = game.power_toughness(creature).0;
    if amount > 0 {
        deal_damage(game, creature, target, amount, false);
    }
    Some(())
}
