//! Counterlash: "Counter target spell. You may cast a nonland card in your hand that shares a card type with that
//! spell without paying its mana cost."

use super::*;
use crate::card::Pred;

pub const HANDLERS: &[Handler] = &[Handler::effect("Counterlash.CounterlashEffect", apply)];

/// Counters the target spell (if possible), then lets the controller cast a nonland card from hand sharing a card
/// type with it without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let types: Vec<CardType> = game.obj(spell).def.types.clone();
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.item.card, cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    if types.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let filter = Filter(vec![Pred::Or { xs: types.into_iter().map(|t| Pred::Type { t }).collect() }]);
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &hand) {
        return None;
    }
    Some(())
}
