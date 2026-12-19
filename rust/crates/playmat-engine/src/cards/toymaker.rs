//! Toymaker: "{1}, {T}, Discard a card: Target noncreature artifact becomes an artifact creature with power and
//! toughness each equal to its mana value until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Toymaker.ToymakerEffect",
    is_target,
    Layer::CardType(add_artifact_creature),
)
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches the targeted permanent while it remains on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Adds the Artifact and Creature card types (layer 4).
fn add_artifact_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness each equal to the permanent's mana value (layer 7b).
fn mana_value_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
