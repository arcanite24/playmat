//! Brand of Ill Omen: "Enchant creature. Cumulative upkeep {R}. Enchanted creature's controller can't cast creature
//! spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("BrandOfIllOmen.BrandOfIllOmenEffect", Rule::CantCast(cant_cast))];

/// `CAST_SPELL` of a creature spell by the enchanted creature's controller
fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    let Some(attached) = game.attached(cx.source) else { return false };
    game.obj(attached).controller == seat && face.is(CardType::Creature)
}
