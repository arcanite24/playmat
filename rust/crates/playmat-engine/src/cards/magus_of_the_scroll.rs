//! Magus of the Scroll: "{3}, {T}: Choose a card name. Reveal a card at random from your hand. If that card has the
//! chosen name, Magus of the Scroll deals 2 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagusOfTheScroll.MagusOfTheScrollEffect", apply)];

/// Reveals a card at random from your hand; if it has the name chosen by `ChooseACardNameEffect`, deals 2 damage to
/// the targeted permanent or player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(name) = name else { return Some(()) };
    if name.is_empty() {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    if !game.obj(card).face_down && game.obj(card).def.name == name {
        if let Some(target) = cx.target(0) {
            deal_damage(game, src, target, 2, false);
        }
    }
    Some(())
}
