//! Grave Pact: "Whenever a creature you control dies, each other player sacrifices a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GravePact.GravePactEffect", apply)];

/// Each other player chooses a creature they control, then all chosen creatures are sacrificed together.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if p == you || game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        to_sac.extend(chosen);
    }
    for perm in to_sac {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
