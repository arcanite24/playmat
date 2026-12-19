//! Obscura Confluence: "Choose three. You may choose the same mode more than once.
//! - Until end of turn, target creature loses all abilities and has base power and toughness 1/1.
//! - Target creature connives.
//! - Target player returns a creature card from their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ObscuraConfluence.ObscuraConfluenceReturnEffect", apply)];

/// Has the targeted player choose a creature card from their graveyard (not targeted) and return it to their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    if game.player(player).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .player(player)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, player, &creatures, &creatures, 1, 1, "creature card in your graveyard")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
