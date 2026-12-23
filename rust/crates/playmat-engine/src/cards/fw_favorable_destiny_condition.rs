//! `FavorableDestinyCondition`: the enchanted creature's controller controls another creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("FavorableDestinyCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let ench = game.obj(source);
    if ench.zone != Zone::Battlefield {
        return false;
    }
    let Some((att, att_zcc)) = ench.attached_to else {
        return false;
    };
    let creature = game.obj(att);
    if creature.zone != Zone::Battlefield || creature.zcc != att_zcc {
        return false;
    }
    let ctrl = creature.controller;
    game.battlefield.iter().any(|&id| {
        id != att && game.obj(id).controller == ctrl && game.has_type(id, CardType::Creature)
    })
}
