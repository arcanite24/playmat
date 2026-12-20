//! Nevermore: "As Nevermore enters the battlefield, name a nonland card. The named card can't be cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule("Nevermore.NevermoreEffect2", Rule::CantCast(cant_cast))];

/// Stops any player from casting spells with the card name chosen as Nevermore entered.
fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, face: &CardDef) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(name) = game.obj(cx.source).chosen_name.as_deref().filter(|n| !n.is_empty()) else {
        return false;
    };
    face.name == name || game.obj(id).def.name == name
}
