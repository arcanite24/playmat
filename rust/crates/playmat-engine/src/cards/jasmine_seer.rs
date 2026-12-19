//! Jasmine Seer: "{2}{W}, {T}: Reveal any number of white cards in your hand. You gain 2 life for each card
//! revealed this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("JasmineSeer.JasmineSeerEffect", apply)];

/// Pays the inline `RevealTargetFromHandCost` for any number of white cards in hand, then gains 2 life for each card
/// revealed this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let hand = game.player(you).hand.clone();
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| game.colors(*c).contains(&Color::W))
        .collect();
    let chosen = choose_cards_rounds(game, d, you, &possible, 0, usize::MAX)?;
    if !chosen.is_empty() {
        let cards = chosen.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    let x = chosen.len() as i32;
    if x > 0 {
        gain_life(game, you, 2 * x);
    }
    Some(())
}
