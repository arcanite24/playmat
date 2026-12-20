//! Apathy: "At the beginning of the upkeep of enchanted creature's controller, that player may discard a card at
//! random. If the player does, untap that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Apathy.ApathyEffect", apply)];

/// Lets the active player discard a card at random to untap the enchanted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else { return Some(()) };
    if !choose_use(game, d, player, "Discard a card at random to untap enchanted creature?")? {
        return Some(());
    }
    if discard_at_random(game, player, 1).is_empty() {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(enchanted) = game.attached(cx.source_id()) else { return Some(()) };
    if !game.obj(enchanted).phased_out {
        untap_permanent(game, enchanted);
    }
    Some(())
}
