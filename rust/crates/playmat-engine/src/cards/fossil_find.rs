//! Fossil Find: "Return a card at random from your graveyard to your hand, then reorder your graveyard as you choose."
//! Matches XMage behavior: returns early after moving the random card to hand.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FossilFind.FossilFindEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    if !gy.is_empty() {
        let i = if gy.len() > 1 { game.rng.next_int_bound(gy.len() as i32) as usize } else { 0 };
        let card = gy[i];
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
