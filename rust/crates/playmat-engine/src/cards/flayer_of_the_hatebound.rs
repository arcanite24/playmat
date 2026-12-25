//! Flayer of the Hatebound: "Undying. Whenever Flayer of the Hatebound or another creature enters from your
//! graveyard, that creature deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FlayerOfTheHatebound.FlayerTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new FlayerEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT)",
        from_your_graveyard,
    ),
    Handler::effect("FlayerOfTheHatebound.FlayerEffect", deal_power_damage),
];

fn from_your_graveyard(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(id) = item.entering else {
        return false;
    };
    let o = game.obj(id);
    o.owner == item.controller && o.entered_from == Some(Zone::Graveyard)
}

fn deal_power_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.item.entering else {
        return Some(());
    };
    let damage = game.power_toughness(creature).0;
    if damage < 1 {
        return Some(());
    }
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    deal_damage(game, creature, target, damage, false);
    Some(())
}
