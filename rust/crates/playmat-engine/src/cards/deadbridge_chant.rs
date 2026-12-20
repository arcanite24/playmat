//! Deadbridge Chant: "At the beginning of your upkeep, choose a card at random in your graveyard. If it's a creature
//! card, put it onto the battlefield. Otherwise, put it into your hand."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeadbridgeChant.DeadbridgeChantEffect", apply)];

/// Choose a card at random from your graveyard; put it onto the battlefield if it's a creature card, else into your
/// hand
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let i = if gy.len() < 2 { 0 } else { game.rng.next_int_bound(gy.len() as i32) as usize };
    let card = gy[i];
    let is_creature = game.has_type(card, CardType::Creature);
    let to = if is_creature { PutCards::Battlefield } else { PutCards::Hand };
    let name = game.obj(card).def.name.clone();
    if !put_cards(game, d, you, &[card], to) {
        return None;
    }
    if log::kept(game) {
        let text = if is_creature { " put onto battlefield for " } else { " put into hand of " };
        log::inform(game, format!("Deadbridge Chant: {name}{text}{}", log::player(you)));
    }
    Some(())
}
