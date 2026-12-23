//! Minas Morgul, Dark Fortress: "{3}{B}, {T}: Put a shadow counter on target creature. For as long as that
//! creature has a shadow counter on it, it's a Wraith in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MinasMorgulDarkFortress.MinasMorgulEffect",
    target_with_shadow_counter,
    Layer::Type(add_wraith),
)
.lasting()];

fn target_with_shadow_counter(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("shadow") >= 1
}

fn add_wraith(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Wraith".to_string()]
}
