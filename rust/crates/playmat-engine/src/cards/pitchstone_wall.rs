//! Pitchstone Wall: "Defender. Whenever you discard a card, you may sacrifice Pitchstone Wall. If you do, return the
//! discarded card from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PitchstoneWall.PitchstoneWallTriggeredAbility",
        "new DiscardCardControllerTriggeredAbility(new PitchstoneWallReturnEffect(), false)",
        any_batch,
    ),
    Handler::effect("PitchstoneWall.PitchstoneWallReturnEffect", apply),
];

/// Offers to sacrifice Pitchstone Wall; if it is sacrificed, returns the discarded card from your graveyard to your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.item.discarded else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || cant_be_sacrificed(game, src) {
        return Some(());
    }
    let message = format!(
        "Sacrifice {} to return the discarded card from your graveyard to your hand?",
        log::object(game, src)
    );
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let before_zcc = game.obj(src).zcc;
    sacrifice(game, src);
    if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == before_zcc {
        return Some(());
    }
    if game.obj(card).zone == Zone::Graveyard && game.obj(card).owner == you {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
