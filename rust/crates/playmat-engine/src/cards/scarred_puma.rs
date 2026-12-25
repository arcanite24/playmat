//! Scarred Puma: "Scarred Puma can't attack unless a black or green creature also attacks."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("ScarredPuma.ScarredPumaEffect", applies, &[Restrict::CantAttack(no_attack)])];

/// Applies to Scarred Puma itself when no other attacking creature is black or green.
fn applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    if permanent != cx.source {
        return false;
    }
    !game.battlefield.iter().any(|&o| {
        let obj = game.obj(o);
        if o == cx.source
            || obj.phased_out
            || (obj.attacking.is_none() && obj.attacking_pw.is_none())
            || !game.has_type(o, CardType::Creature)
        {
            return false;
        }
        let colors = game.colors(o);
        colors.contains(&crate::card::Color::B) || colors.contains(&crate::card::Color::G)
    })
}

fn no_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
