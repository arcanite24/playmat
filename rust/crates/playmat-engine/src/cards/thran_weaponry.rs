//! Thran Weaponry: "{2}, {T}: All creatures get +2/+2 for as long as Thran Weaponry remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ThranWeaponry.ThranWeaponryEffect",
    affects,
    Layer::ModifyPt(plus_two),
)
.lasting()];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || !src.tapped {
        return false;
    }
    game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Creature)
}

fn plus_two(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (2, 2)
}
