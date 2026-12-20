//! Martyr's Cry: "Exile all white creatures. For each creature exiled this way, its controller draws a card."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("MartyrsCry.MartyrsCryEffect", apply)];

/// Exiles all active white creatures, then each player draws a card for each creature they controlled that was
/// exiled this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<(ObjId, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.has_type(id, CardType::Creature)
                && game.colors(id).contains(&Color::W)
        })
        .map(|id| (id, game.obj(id).controller))
        .collect();
    let mut counts = vec![0usize; game.seats()];
    for (id, ctrl) in creatures {
        if game.obj(id).zone == Zone::Battlefield {
            counts[ctrl] += 1;
            game.move_to(id, Zone::Exile);
        }
    }
    for (seat, n) in counts.into_iter().enumerate() {
        if n > 0 {
            draw(game, seat, n);
        }
    }
    Some(())
}
