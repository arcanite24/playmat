//! Sydri, Galvanic Genius: "{U}: Target noncreature artifact becomes an artifact creature with power and toughness
//! each equal to its mana value until end of turn. {W}{B}: Target artifact creature gains deathtouch and lifelink
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SydriGalvanicGenius.SydriGalvanicGeniusEffect",
    is_target,
    Layer::CardType(artifact_creature),
)
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches the targeted permanent while it remains the same object on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Ensures the permanent has both Artifact and Creature card types in Layer 4.
fn artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness equal to the permanent's mana value in Layer 7b.
fn mana_value_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
