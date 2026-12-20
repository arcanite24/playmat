//! Steel Golem: "You can't cast creature spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule("SteelGolem.SteelGolemEffect", Rule::CantCast(cant_cast_creature))];

fn cant_cast_creature(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    seat == cx.controller && face.types.contains(&CardType::Creature)
}
