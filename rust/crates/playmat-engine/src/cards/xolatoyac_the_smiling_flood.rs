//! Xolatoyac, the Smiling Flood: "Whenever Xolatoyac, the Smiling Flood enters the battlefield or attacks, put a
//! flood counter on target land. That land is an Island in addition to its other types for as long as it has a
//! flood counter on it. At the beginning of your end step, untap each permanent you control with a counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "XolatoyacTheSmilingFlood.XolatoyacTheSmilingFloodEffect",
    affects,
    Layer::Type(island),
)
.lasting()];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("flood") >= 1
}

fn island(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Island".to_string()]
}
