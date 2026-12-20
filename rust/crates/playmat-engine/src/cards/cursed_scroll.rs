//! Cursed Scroll: "{3}, {T}: Name a card. Reveal a card at random from your hand. If that card has the chosen name,
//! Cursed Scroll deals 2 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CursedScroll.CursedScrollEffect", apply)];

/// Reveals a random card from the controller's hand; if it has the chosen name, deals 2 damage to the target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(card_name) = name.filter(|n| !n.is_empty()) else { return Some(()) };
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: vec![(card, Zone::Hand)] });
    if game.obj(card).def.name == card_name {
        if let Some(target) = cx.target(0) {
            match target {
                Target::Obj(id) => {
                    if game.obj(id).zone == Zone::Battlefield {
                        deal_damage(game, src, Target::Obj(id), 2, false);
                    }
                }
                Target::Player(p) => {
                    deal_damage(game, src, Target::Player(p), 2, false);
                }
            }
        }
    }
    Some(())
}
