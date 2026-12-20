//! King Solomon's Frogs: "Flash. When King Solomon's Frogs enters, if you cast it, for each opponent, exile up to one
//! target permanent that player controls with mana value 3 or greater. For each permanent exiled this way, its
//! controller draws a card. {3}, {T}, Exile King Solomon's Frogs: You become the monarch."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KingSolomonsFrogs.KingSolomonsFrogsEffect", apply)];

/// Exiles each targeted permanent still on the battlefield, then has each controller draw a card for each of their
/// permanents exiled this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut targets = Vec::new();
    for t in cx.legal.iter().flatten() {
        if let Target::Obj(o) = *t {
            if game.obj(o).zone == Zone::Battlefield && !targets.contains(&o) {
                targets.push(o);
            }
        }
    }
    if targets.is_empty() {
        return Some(());
    }
    let controllers: Vec<(ObjId, Seat)> =
        targets.iter().map(|&o| (o, game.obj(o).controller)).collect();
    for &o in &targets {
        game.move_to(o, Zone::Exile);
    }
    let seats = game.seats();
    let mut draws = vec![0usize; seats];
    for (o, ctrl) in controllers {
        if game.obj(o).zone == Zone::Exile {
            draws[ctrl] += 1;
        }
    }
    let you = cx.controller();
    for i in 0..seats {
        let p = (you + i) % seats;
        if draws[p] > 0 && !game.player(p).lost {
            draw(game, p, draws[p]);
        }
    }
    Some(())
}
