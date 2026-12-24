//! Progenitor's Icon: "{T}: The next spell of the chosen type you cast this turn can be cast as though it had flash."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "ProgenitorsIcon.ProgenitorsIconAsThoughEffect",
    AsThough::Flash(flash),
)
.on_start(start)];

fn chosen_type_spells_cast(game: &Game, seat: Seat, subtype: &str) -> i32 {
    game.watch
        .spells
        .iter()
        .filter(|s| s.caster == seat && game.has_subtype(s.card, subtype))
        .count() as i32
}

fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let count = game
        .obj(cx.source)
        .chosen_type
        .as_deref()
        .map_or(0, |st| chosen_type_spells_cast(game, cx.controller, st));
    cx.set_left(game, count);
    Some(cx.targets.to_vec())
}

fn flash(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> bool {
    if seat != cx.controller {
        return false;
    }
    let Some(st) = game.obj(cx.source).chosen_type.as_deref() else {
        return false;
    };
    if cx.left(game, 0) != chosen_type_spells_cast(game, cx.controller, st) {
        return false;
    }
    face.has_subtype(st) || game.has_subtype(id, st)
}
