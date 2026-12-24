//! Phyrexian Devourer: "When Phyrexian Devourer's power is 7 or greater, sacrifice it.
//! Exile the top card of your library: Put X +1/+1 counters on Phyrexian Devourer, where X is the exiled card's
//! mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PhyrexianDevourer.PhyrexianDevourerStateTriggeredAbility",
        "StateTriggeredAbility",
        power_seven_or_more,
    ),
    Handler::pay_cost("PhyrexianDevourer.ExileTopCardLibraryCost", can_pay, pay),
    Handler::effect("PhyrexianDevourer.PhyrexianDevourerEffect", apply),
];

fn power_seven_or_more(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let o = game.obj(item.card);
    o.zone == Zone::Battlefield && game.power_toughness(item.card).0 >= 7
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !game.player(cx.seat).library.is_empty()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(&top_card) = game.player(cx.seat).library.first() else {
        return Some(false);
    };
    game.move_to(top_card, Zone::Exile);
    if let Some(top) = Arc::make_mut(&mut game.stack)
        .last_mut()
        .filter(|t| t.card == cx.source && t.ability.is_some())
    {
        top.cost_exiled.push(top_card);
    }
    Some(true)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&exiled) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    let amount = game.obj(exiled).def.cost.mana_value() as i32;
    if amount > 0 && cx.source_on_battlefield(game) {
        put_counters(game, cx.source_id(), "+1/+1", amount, cx.controller());
    }
    Some(())
}
