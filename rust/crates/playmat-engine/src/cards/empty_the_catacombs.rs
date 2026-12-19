//! Empty the Catacombs: "Each player returns all creature cards from their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmptyTheCatacombs.EmptyTheCatacombsEffect", apply)];

/// Moves every creature card in each living player's graveyard to its owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut to_hand: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        for &c in &game.player(p).graveyard {
            if game.obj(c).is(CardType::Creature) {
                to_hand.push(c);
            }
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
