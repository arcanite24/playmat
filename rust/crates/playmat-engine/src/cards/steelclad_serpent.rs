//! Steelclad Serpent: "Steelclad Serpent can't attack unless you control another artifact."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("SteelcladSerpent.SteelcladSerpentEffect", applies, &[Restrict::CantAttack(always)])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
        && !game.battlefield.iter().any(|&o| {
            o != cx.source && game.obj(o).controller == cx.controller && game.has_type(o, CardType::Artifact)
        })
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
