//! `SnowDevilCondition`: enchanted creature is blocking and you control a snow land.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SnowDevilCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let ench = game.obj(source);
    if ench.zone != Zone::Battlefield {
        return false;
    }
    let Some((att, att_zcc)) = ench.attached_to else {
        return false;
    };
    let creature = game.obj(att);
    if creature.zone != Zone::Battlefield || creature.zcc != att_zcc || creature.blocking.is_empty() {
        return false;
    }
    let ctrl = ench.controller;
    game.battlefield.iter().any(|&id| {
        game.obj(id).controller == ctrl
            && game.has_type(id, CardType::Land)
            && game.has_supertype(id, "SNOW")
    })
}
