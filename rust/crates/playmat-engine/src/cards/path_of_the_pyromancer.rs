//! Path of the Pyromancer: "Discard all the cards in your hand. Add {R} for each card discarded this way, then draw
//! that many cards plus one. Will of the Planeswalkers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PathOfThePyromancer.PathOfThePyromancerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand_len = game.player(you).hand.len() as i32;
    let discarded = if hand_len > 0 { discard(game, d, you, hand_len).len() as i32 } else { 0 };
    if d.stopped() {
        return None;
    }
    if discarded > 0 {
        game.player_mut(you).add_pool_mana(Mana::of(Color::R, discarded as u32), false, false);
    }
    draw(game, you, (discarded + 1) as usize);
    Some(())
}
