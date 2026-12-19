//! Leyline of Singularity: "If Leyline of Singularity is in your opening hand, you may begin the game with it on the
//! battlefield. All nonland permanents are legendary."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LeylineOfSingularity.SetSupertypeAllEffect",
    is_nonland_permanent,
    Layer::SuperType(legendary),
)];

/// Matches every nonland permanent on the battlefield while Leyline of Singularity is on the battlefield.
fn is_nonland_permanent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && !game.has_type(id, CardType::Land)
}

/// Adds the legendary supertype in Layer 4.
fn legendary(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["LEGENDARY".into()]
}
