//! Curse of Exhaustion: "Enchant player. Enchanted player can't cast more than one spell each turn."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("CurseOfExhaustion.CurseOfExhaustionEffect", Rule::CantCast(cant_cast))];

fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _: ObjId, _: &CardDef) -> bool {
    game.attached_player(cx.source) == Some(seat) && game.player(seat).spells_cast > 0
}
