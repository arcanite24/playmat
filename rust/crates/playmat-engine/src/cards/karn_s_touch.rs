//! Karn's Touch: "Target noncreature artifact becomes an artifact creature with power and toughness each equal to its
//! mana value until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "KarnsTouch.KarnsTouchEffect",
    target_artifact,
    Layer::CardType(add_artifact_creature),
)
.and_layers(&[Layer::SetPt(set_pt_to_mana_value)])];

/// Matches the targeted permanent while it remains on the battlefield.
fn target_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds Artifact and Creature card types in Layer 4.
fn add_artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness each equal to the artifact's mana value in Layer 7b.
fn set_pt_to_mana_value(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
