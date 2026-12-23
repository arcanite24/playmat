//! All Hallow's Eve: "Exile All Hallow's Eve with two scream counters on it. At the beginning of your upkeep, if
//! All Hallow's Eve is exiled with a scream counter on it, remove a scream counter from it. If there are no more
//! scream counters on it, put it into your graveyard and each player returns all creature cards from their graveyard
//! to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AllHallowsEve.AllHallowsEveEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Exile || game.obj(src).counter("scream") > 0 {
        return Some(());
    }
    game.move_to(src, Zone::Graveyard);
    let mut to_return: Vec<(ObjId, Seat)> = Vec::new();
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if game.player(p).lost {
            continue;
        }
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Creature) {
                to_return.push((c, p));
            }
        }
    }
    for (c, owner) in to_return {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, owner, false);
        }
    }
    Some(())
}
