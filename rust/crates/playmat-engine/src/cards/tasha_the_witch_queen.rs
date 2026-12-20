//! Tasha, the Witch Queen: "-3: You may cast a spell from among cards in exile with page counters on them without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TashaTheWitchQueen.TashaTheWitchQueenCastEffect", apply)];

/// Lets the controller cast a spell from among cards in exile with page counters on them without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).counter("page") > 0)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let card = match cards.len() {
        1 => cards[0],
        _ => {
            let rule = item_rule(game, cx.item);
            let Some(c) = choose_cards(game, d, you, &cards, &cards, 0, 1, &rule)?.first().copied() else {
                return Some(());
            };
            c
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
