//! Sacred Rites: "Discard any number of cards. Creatures you control get +0/+1 until end of turn for each card
//! discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SacredRites.SacredRitesEffect", apply)];

/// Discards any number of cards from the controller's hand and boosts creatures they control by +0/+1 per card
/// discarded until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards_rounds_rule(game, d, you, &hand, 0, usize::MAX, &rule)?;
    for c in &chosen {
        discard_card(game, you, *c);
    }
    game.discarded_cards();
    let n = chosen.len() as i32;
    if n > 0 {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
            .collect();
        for c in creatures {
            boost(game, c, 0, n, Duration::EndOfTurn);
        }
    }
    Some(())
}
