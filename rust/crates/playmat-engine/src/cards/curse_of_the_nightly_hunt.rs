//! Curse of the Nightly Hunt: "Enchant player. Creatures enchanted player controls attack each combat if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "CurseOfTheNightlyHunt.CurseOfTheNightlyHuntEffect",
    applies,
    &[Require::MustAttack(always_true)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(enchanted) = game.obj(cx.source).attached_to_player else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == enchanted && game.has_type(id, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
