//! Search for Survivors: "Reorder your graveyard at random. An opponent chooses a card at random
//! in your graveyard. If it's a creature card, put it onto the battlefield. Otherwise, exile it."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("SearchForSurvivors.SearchForSurvivorsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut gy = game.player(you).graveyard.clone();
    let mut n = gy.len();
    while n > 1 {
        n -= 1;
        let r = game.rng.next_int_bound((n + 1) as i32) as usize;
        gy.swap(r, n);
    }
    game.player_mut(you).graveyard.clone_from(&gy);
    if !gy.is_empty() {
        let idx = if gy.len() > 1 { game.rng.next_int_bound(gy.len() as i32) as usize } else { 0 };
        let card = gy[idx];
        game.revealed.push(Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Graveyard)],
        });
        if game.has_type(card, CardType::Creature) {
            enter_battlefield(game, d, card, you, false);
        } else {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
