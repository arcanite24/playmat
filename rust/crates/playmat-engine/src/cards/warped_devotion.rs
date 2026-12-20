//! Warped Devotion: "Whenever a permanent is returned to a player's hand, that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "WarpedDevotion.WarpedDevotionTriggeredAbility",
        "new ZoneChangeAllTriggeredAbility(Zone.BATTLEFIELD, Zone.BATTLEFIELD, Zone.HAND, new WarpedDevotionDiscardEffect(), StaticFilters.FILTER_PERMANENT, \"Whenever a permanent is returned to a player's hand, \", false)",
        any_batch,
    ),
    Handler::effect("WarpedDevotion.WarpedDevotionDiscardEffect", discard_by_owner),
];

/// Has the owner of the permanent that was returned to hand discard a card.
fn discard_by_owner(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(left) = cx.item.left else { return Some(()) };
    let owner = game.obj(left).owner;
    cx.run_on(
        game,
        d,
        &[EffectDef::DiscardTargetEffect { amount: Amount::Fixed(1), random: false }],
        vec![Target::Player(owner)],
    );
    Some(())
}
