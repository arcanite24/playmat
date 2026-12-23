//! Aquitect's Will: "Put a flood counter on target land. That land is an Island in addition to its other types for
//! as long as it has a flood counter on it. If you control a Merfolk, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AquitectsWill.AquitectsWillEffect",
    affects,
    Layer::Type(add_island),
)
.lasting()];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(land) = cx.target_obj(game, 0) else {
        return false;
    };
    land == id && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("flood") >= 1
}

fn add_island(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Island".to_string()]
}
