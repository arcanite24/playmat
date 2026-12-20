//! `AttachedPermanentToughnessCount`: toughness of the permanent this source is (or was last)
//! attached to, clamped to at least 0.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AttachedPermanentToughnessCount", calc)];

fn calc(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let src = game.obj(source);
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((to, tz)) = attached else {
        return 0;
    };
    let att = game.obj(to);
    let toughness = if att.zone == Zone::Battlefield && att.zcc == tz {
        game.power_toughness(to).1
    } else if let Some(t) = att.toughness_lki {
        t
    } else {
        game.power_toughness(to).1
    };
    toughness.max(0)
}
