//! Mr. Foxglove: "Lifelink. Whenever Mr. Foxglove attacks, draw cards equal to the number of cards in defending
//! player's hand minus the number of cards in your hand. If you didn't draw cards this way, you may put a creature
//! card from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MrFoxglove.MrFoxgloveEffect", apply)];

/// Draws the difference between the defending player's hand size and the controller's hand size; if no cards were
/// drawn that way, optionally puts a creature card from hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(def_player) = cx.player(0) else {
        return Some(());
    };
    let diff = game.player(def_player).hand.len() as i32 - game.player(you).hand.len() as i32;
    let drawn_before = game.player(you).drawn;
    if diff > 0 {
        dredge_or_draw(game, d, you, diff as usize);
        if d.stopped() {
            return None;
        }
    }
    let drawn = game.player(you).drawn.saturating_sub(drawn_before);
    if (diff <= 0 || drawn == 0)
        && choose_use(game, d, you, "Put a creature card from your hand onto the battlefield?")?
    {
        let hand = game.player(you).hand.clone();
        let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        if !creatures.is_empty() {
            let chosen = choose_cards(game, d, you, &hand, &creatures, 1, 1, &item_rule(game, cx.item))?;
            if let Some(&card) = chosen.first() {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
