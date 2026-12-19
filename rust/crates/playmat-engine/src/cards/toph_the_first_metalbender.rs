//! Toph, the First Metalbender: "Nontoken artifacts you control are lands in addition to their other types.
//! At the beginning of your end step, earthbend 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TophTheFirstMetalbender.TophTheFirstMetalbenderEffect",
    affects,
    Layer::CardType(add_land_type),
)];

/// Nontoken artifacts controlled by Toph's controller on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && !o.token
        && game.has_type(id, CardType::Artifact)
}

/// Adds the Land card type in Layer 4.
fn add_land_type(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Land]
}
