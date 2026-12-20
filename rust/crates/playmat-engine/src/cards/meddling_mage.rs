//! Meddling Mage: "As Meddling Mage enters, choose a nonland card name. Spells with the chosen name can't be cast."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("MeddlingMage.MeddlingMageReplacementEffect", Rule::CantCast(cant_cast))];

fn cant_cast(game: &Game, cx: &StaticCx, _: Seat, _: ObjId, face: &CardDef) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && !face.name.is_empty()
        && game.obj(cx.source).chosen_name.as_deref() == Some(face.name.as_str())
}
