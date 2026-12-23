//! Teferi, Mage of Zhalfir: "Flash. Creature cards you own that aren't on the battlefield have flash. Each opponent
//! can cast spells only any time they could cast a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("TeferiMageOfZhalfir.TeferiMageOfZhalfirAddFlashEffect", AsThough::Flash(creature_flash)),
    Handler::rule("TeferiMageOfZhalfir.TeferiMageOfZhalfirReplacementEffect", Rule::CantCast(opponents_sorcery_only)),
];

fn creature_flash(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> bool {
    seat == cx.controller
        && game.obj(id).owner == cx.controller
        && game.obj(id).zone != Zone::Battlefield
        && face.types.contains(&CardType::Creature)
}

fn opponents_sorcery_only(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    if !cx.opponent(seat) {
        return false;
    }
    let can_sorcery = game.active == Some(seat)
        && matches!(game.step, Some(Step::PrecombatMain | Step::PostcombatMain))
        && game.stack.is_empty();
    !can_sorcery
}
