//! Curfew: "Each player returns a creature they control to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Curfew.CurfewEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut seat = cx.controller();
    let mut order = Vec::new();
    for _ in 0..game.seats() {
        if !game.player(seat).lost && !order.contains(&seat) {
            order.push(seat);
        }
        seat = game.next_living_seat(seat);
        if order.contains(&seat) {
            break;
        }
    }
    for p in order {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| {
                game.obj(*id).controller == p && !game.obj(*id).phased_out && game.has_type(*id, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, "")?;
        if let Some(&c) = chosen.first().filter(|&&c| game.obj(c).zone == Zone::Battlefield) {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
