//! Aether Charge: "Whenever a Beast you control enters, you may have it deal 4 damage to target opponent or
//! planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AetherCharge.AetherChargeTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new AetherChargeEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, true)",
        is_beast,
    ),
    Handler::effect("AetherCharge.AetherChargeEffect", deal_4),
];

fn is_beast(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(entering) = item.entering else { return false };
    game.has_subtype(entering, "Beast")
}

fn deal_4(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(beast) = cx.item.entering else { return Some(()) };
    let Some(target) = cx.target(0) else { return Some(()) };
    deal_damage(game, beast, target, 4, false);
    Some(())
}
