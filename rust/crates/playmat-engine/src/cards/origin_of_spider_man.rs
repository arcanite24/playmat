//! Origin of Spider-Man: Saga with chapters:
//! I: Create a 2/1 green Spider creature token with reach.
//! II: Put a +1/+1 counter on target creature you control. It becomes a legendary Spider Hero in addition to its other
//! types.
//! III: Target creature you control gains double strike until end of turn.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("OriginOfSpiderMan.OriginOfSpiderManEffect", is_target, Layer::Type(add_subtypes))
        .and_layers(&[Layer::SuperType(add_supertype)])
        .lasting(),
];

/// Matches the targeted permanent while it remains the same object on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds the Spider and Hero subtypes in Layer 4.
fn add_subtypes(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Spider".into(), "Hero".into()]
}

/// Adds the legendary supertype in Layer 4.
fn add_supertype(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["LEGENDARY".into()]
}
