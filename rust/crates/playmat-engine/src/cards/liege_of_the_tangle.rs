//! Liege of the Tangle: "Trample. Whenever Liege of the Tangle deals combat damage to a player, you may choose any
//! number of target lands you control and put an awakening counter on each of them. Each of those lands is an 8/8
//! green Elemental creature for as long as it has an awakening counter on it. They're still lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LiegeOfTheTangle.LiegeOfTheTangleEffect",
    is_awakened_land,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::Type(add_elemental), Layer::Color(add_green), Layer::SetPt(eight_eight)])
.lasting()];

/// Matches any of the targeted lands while it remains the same battlefield permanent with an awakening counter.
fn is_awakened_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.counter("awakening") > 0
        && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc)
}

fn add_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn add_elemental(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Elemental".into()]
}

fn add_green(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], false))
}

fn eight_eight(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (8, 8)
}
