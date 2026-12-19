//! Volrath's Dungeon: "Pay 5 life: Destroy Volrath's Dungeon. Any player may activate this ability, but only during
//! their turn. Discard a card: Target player puts a card from their hand on top of their library. Activate only as a
//! sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VolrathsDungeon.VolrathsDungeonEffect", apply)];

/// Has the targeted player choose a card from their hand and puts it on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let hand = game.player(target).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        target,
        &hand,
        &hand,
        1,
        1,
        "Put a card from your hand on top of your library",
    )?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            to_library(game, card, true);
        }
    }
    Some(())
}
