//! `LivingDeathEffect`: "Each player exiles all creature cards from their graveyard, then sacrifices all creatures
//! they control, then puts all cards they exiled this way onto the battlefield" (Living Death, Living End).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LivingDeathEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> = (0..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();

    // 1. Each player exiles all creature cards from their graveyard.
    let mut exiled: Vec<(ObjId, u32, Seat)> = Vec::new();
    for p in &players {
        let cards: Vec<ObjId> = game
            .player(*p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Creature))
            .collect();
        for c in cards {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push((c, game.obj(c).zcc, *p));
            }
        }
    }

    // 2. Sacrifice all creatures on the battlefield.
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }

    // 3. Put all cards exiled this way onto the battlefield under their owners' control in turn order.
    for (c, zcc, owner) in exiled {
        if game.obj(c).zone == Zone::Exile && game.obj(c).zcc == zcc {
            put_onto_battlefield(game, d, c, owner);
            if d.stopped() {
                return None;
            }
        }
    }

    Some(())
}
