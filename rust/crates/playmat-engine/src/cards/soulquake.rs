//! Soulquake: "Return all creatures on the battlefield and all creature cards in graveyards to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Soulquake.SoulquakeEffect", apply)];

/// Returns all creatures on the battlefield and all creature cards in all players' graveyards to their owners'
/// hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_hand: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature))
        .collect();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Creature) {
                to_hand.push(c);
            }
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
