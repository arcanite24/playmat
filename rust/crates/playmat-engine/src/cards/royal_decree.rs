//! Royal Decree: "Whenever a Swamp, Mountain, black permanent, or red permanent becomes tapped, Royal Decree deals
//! 1 damage to that permanent's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RoyalDecree.RoyalDecreeAbility",
        "new BecomesTappedTriggeredAbility(new RoyalDecreeDamageEffect(), false, filter, true)",
        any_batch,
    ),
    Handler::effect("RoyalDecree.RoyalDecreeDamageEffect", deal_1_to_controller),
];

/// Deals 1 damage from Royal Decree to the controller of the permanent that became tapped.
fn deal_1_to_controller(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    let controller = game.obj(perm).controller;
    deal_damage(game, cx.source_id(), Target::Player(controller), 1, false);
    Some(())
}
