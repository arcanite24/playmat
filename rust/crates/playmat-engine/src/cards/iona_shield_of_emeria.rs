//! Iona, Shield of Emeria: "Flying. As Iona, Shield of Emeria enters the battlefield, choose a color. Your opponents
//! can't cast spells of the chosen color."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("IonaShieldOfEmeria.IonaShieldOfEmeriaReplacementEffect", Rule::CantCast(cant_cast))];

/// Stops opponents from casting spells that have the color chosen as Iona entered.
fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || !cx.opponent(seat) {
        return false;
    }
    let Some(color) = super::hall_of_triumph::chosen_color(game, cx.source) else {
        return false;
    };
    face.colors.contains(&color)
}
