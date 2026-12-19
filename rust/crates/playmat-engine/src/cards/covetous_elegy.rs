//! Covetous Elegy: "Each player chooses up to two creatures they control, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CovetousElegy.CovetousElegyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut kept: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| {
                let o = game.obj(*id);
                o.controller == p && !o.phased_out && game.has_type(*id, CardType::Creature)
            })
            .collect();
        let chosen = pick_objects(game, d, p, &possible, 0, 2)?;
        kept.extend(chosen);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !game.obj(*id).phased_out && game.has_type(*id, CardType::Creature))
        .collect();
    for perm in creatures {
        if !kept.contains(&perm) && game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
