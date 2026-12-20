//! Ivy Seer: "{2}{G}, {T}: Reveal any number of green cards in your hand. Target creature gets +X/+X until end of
//! turn, where X is the number of cards revealed this way."

use super::*;
use crate::card::{Color, Duration};

pub const HANDLERS: &[Handler] = &[Handler::effect("IvySeer.IvySeerEffect", apply)];

/// Pays the inline `RevealTargetFromHandCost` for any number of green cards in hand, then boosts the target creature
/// by +X/+X until end of turn, where X is the number of cards revealed this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let hand = game.player(you).hand.clone();
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| game.colors(*c).contains(&Color::G))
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
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            boost(game, target, x, x, Duration::EndOfTurn);
        }
    }
    Some(())
}
