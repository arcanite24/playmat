//! Conqueror's Flail: "Equipped creature gets +1/+1 for each color among permanents you control. As long as Conqueror's
//! Flail is attached to a creature, your opponents can't cast spells during your turn. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("ConquerorsFlail.ConquerorsFlailEffect", Rule::CantCast(cant_cast))];

/// `CAST_SPELL`: opponents can't cast spells during your turn while this Equipment is attached to a creature.
fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    game.active == Some(cx.controller)
        && cx.opponent(seat)
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source).is_some_and(|perm| {
            game.obj(perm).zone == Zone::Battlefield && game.has_type(perm, CardType::Creature)
        })
}
