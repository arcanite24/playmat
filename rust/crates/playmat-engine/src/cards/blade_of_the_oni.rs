//! Blade of the Oni: "Menace. Equipped creature has base power and toughness 5/5, has menace, and is a black Demon
//! in addition to its other colors and types. Reconfigure {2}{B}{B}."

use super::*;
use crate::card::{AbilityDef, Color};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BladeOfTheOni.BladeOfTheOniEffect",
    equipped,
    Layer::Type(demon),
)
.and_layers(&[
    Layer::Color(black),
    Layer::Ability(menace),
    Layer::SetPt(five_five),
])];

fn equipped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

fn demon(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Demon".into()]
}

fn black(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], false))
}

fn menace(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::MenaceAbility]
}

fn five_five(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (5, 5)
}
