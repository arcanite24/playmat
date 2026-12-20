//! Siege Behemoth: "Hexproof. As long as Siege Behemoth is attacking, for each creature you control, you may have
//! that creature assign its combat damage as though it weren't blocked."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("SiegeBehemoth.SiegeBehemothEffect", AsThough::DamageNotBlocked(applies))];

fn applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> Option<bool> {
    let src = game.obj(cx.source);
    let atk = game.obj(attacker);
    (src.zone == Zone::Battlefield
        && src.attacking.is_some()
        && atk.zone == Zone::Battlefield
        && atk.controller == cx.controller
        && game.has_type(attacker, CardType::Creature))
    .then_some(true)
}
