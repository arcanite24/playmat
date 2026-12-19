//! Scent of Cinder: "Reveal any number of red cards in your hand. Scent of Cinder deals X damage to any target, where
//! X is the number of cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScentOfCinder.ScentOfCinderEffect", apply)];

/// Pays the inline `RevealTargetFromHandCost` for any number of red cards in hand, then deals X damage to the target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let hand = game.player(you).hand.clone();
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| game.colors(*c).contains(&Color::R))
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
    let amount = chosen.len() as i32;
    if amount <= 0 {
        return Some(());
    }
    if let Some(target) = cx.target(0) {
        deal_damage(game, src, target, amount, false);
    }
    Some(())
}
