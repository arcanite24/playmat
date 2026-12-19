//! Scent of Jasmine: "Reveal any number of white cards in your hand. You gain 2 life for each card revealed this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScentOfJasmine.ScentOfJasmineEffect", apply)];

/// Lets the controller reveal any number of white cards from their hand and gain 2 life per card revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|c| game.colors(*c).contains(&Color::W)).collect();
    if game.player(you).hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &possible, 0, usize::MAX)?;
    if !chosen.is_empty() {
        let zcc = game.obj(src).zcc;
        let cards = chosen.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
        gain_life(game, you, 2 * chosen.len() as i32);
    }
    Some(())
}
