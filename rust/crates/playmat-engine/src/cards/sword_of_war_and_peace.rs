//! Sword of War and Peace: "Whenever equipped creature deals combat damage to a player, Sword of War and Peace
//! deals damage to that player equal to the number of cards in their hand and you gain 1 life for each card in
//! your hand." (`SwordOfWarAndPeaceAbility`, `SwordOfWarAndPeaceDamageEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SwordOfWarAndPeace.SwordOfWarAndPeaceAbility",
        "new DealsDamageToAPlayerAttachedTriggeredAbility(new SwordOfWarAndPeaceDamageEffect(), \"equipped creature\", false, true, true)",
        any_batch,
    ),
    Handler::effect("SwordOfWarAndPeace.SwordOfWarAndPeaceDamageEffect", damage_and_gain),
];

fn damage_and_gain(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let opp_hand = game.player(player).hand.len() as i32;
    if opp_hand > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), opp_hand, false);
    }
    let my_hand = game.player(cx.controller()).hand.len() as i32;
    if my_hand > 0 {
        gain_life(game, cx.controller(), my_hand);
    }
    Some(())
}
