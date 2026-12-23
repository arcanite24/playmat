//! Shade's Breath: "Until end of turn, each creature you control becomes a black Shade and gains '{B}: This creature
//! gets +1/+1 until end of turn.'"

use super::*;
use crate::card::NON_CREATURE_TYPES;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("ShadesBreath.ShadesBreathSetColorEffect", affects, Layer::Color(set_black)),
    Handler::continuous("ShadesBreath.ShadesBreathSetSubtypeEffect", affects, Layer::SetSubTypes(set_shade)),
];

/// Matches creatures you control on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// Sets color to black (replacing previous colors).
fn set_black(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], true))
}

/// Replaces all creature subtypes with Shade while keeping non-creature subtypes.
fn set_shade(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    out.push("Shade".into());
    Some(out)
}
