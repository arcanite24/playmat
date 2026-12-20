//! Cinder Seer: "{2}{R}, {T}: Reveal any number of red cards in your hand. Cinder Seer deals X damage to any
//! target, where X is the number of cards revealed this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("CinderSeer.CinderSeerEffect", apply)];

/// Reveals any number of red cards from the controller's hand, then deals damage equal to the count revealed to
/// the target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let red: Vec<ObjId> = hand.iter().copied().filter(|&c| game.colors(c).contains(&Color::R)).collect();
    let chosen = if red.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &red, 0, red.len())?
    };
    if !chosen.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        let cards = chosen.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
    }
    let x = chosen.len() as i32;
    if x > 0 {
        if let Some(target) = cx.target(0) {
            let valid = match target {
                Target::Player(p) => !game.player(p).lost,
                Target::Obj(o) => game.obj(o).zone == Zone::Battlefield,
            };
            if valid {
                deal_damage(game, cx.source_id(), target, x, false);
            }
        }
    }
    Some(())
}
