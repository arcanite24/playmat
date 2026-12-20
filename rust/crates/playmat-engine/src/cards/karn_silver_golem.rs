//! Karn, Silver Golem: "Whenever Karn, Silver Golem blocks or becomes blocked, it gets -4/+4 until end of turn.
//! {1}: Target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "KarnSilverGolem.KarnSilverGolemEffect",
    target_artifact,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches the targeted permanent while it remains the same object on the battlefield.
fn target_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Adds the Creature card type (layer 4).
fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Sets base power and toughness each equal to the permanent's mana value (layer 7b).
fn mana_value_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
