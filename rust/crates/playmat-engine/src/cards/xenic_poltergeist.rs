//! Xenic Poltergeist: "{T}: Until your next upkeep, target noncreature artifact becomes an artifact creature with
//! power and toughness each equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "XenicPoltergeist.XenicPoltergeistEffect",
    is_target,
    Layer::CardType(artifact_creature),
)
.and_layers(&[Layer::SetPt(mv_pt)])
.until_your_next_turn()];

/// Matches the targeted permanent while it remains the same object on the battlefield.
/// Note: `.until_your_next_turn()` clears at the beginning of the controller's next turn (just before upkeep).
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds Artifact and Creature card types in Layer 4.
fn artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness each equal to the artifact's mana value in Layer 7b.
fn mv_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
