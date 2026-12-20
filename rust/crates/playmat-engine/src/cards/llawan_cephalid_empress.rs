//! Llawan, Cephalid Empress: "When Llawan, Cephalid Empress enters the battlefield, return all blue creatures your
//! opponents control to their owners' hands. Your opponents can't cast blue creature spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("LlawanCephalidEmpress.LlawanCephalidRuleModifyingEffect", Rule::CantCast(cant_cast))];

fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> bool {
    if !cx.opponent(seat) || !face.is(CardType::Creature) || face.has(&AbilityDef::DevoidAbility) {
        return false;
    }
    if std::ptr::eq(face, &*game.obj(id).def) {
        game.colors(id).contains(&Color::U)
    } else {
        face.colors.contains(&Color::U)
    }
}
