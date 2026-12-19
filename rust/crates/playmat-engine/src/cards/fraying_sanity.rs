//! Fraying Sanity: "Enchant player. At the beginning of each end step, enchanted player mills X cards, where X is
//! the total number of cards put into their graveyard from anywhere this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FrayingSanity.FrayingSanityTriggeredAbility",
        "new BeginningOfEndStepTriggeredAbility(TargetController.ANY, new FrayingSanityEffect(), false)",
        any_batch,
    ),
    Handler::effect("FrayingSanity.FrayingSanityEffect", mill_enchanted),
];

/// Mills the enchanted player (using LKI if Fraying Sanity left the battlefield before resolution) for the number of
/// cards put into their graveyard from anywhere this turn.
fn mill_enchanted(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        src.attached_to_player
    } else {
        src.lki_attached_to_player
    };
    let Some(player) = enchanted else { return Some(()) };
    let amount = game.watch.to_graveyard.iter().filter(|(c, _, _)| game.obj(*c).owner == player).count() as i32;
    if amount > 0 {
        cx.run_on(
            game,
            d,
            &[EffectDef::MillCardsTargetEffect { amount: crate::card::Amount::Fixed(amount) }],
            vec![Target::Player(player)],
        );
    }
    Some(())
}
