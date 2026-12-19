//! Tangletrove Kelp: "Ward {2}. At the beginning of each combat, other Clues you control become 6/6 Plant creatures
//! in addition to their other types until end of turn. {2}, Sacrifice Tangletrove Kelp: Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TangletroveKelp.TangletroveKelpEffect",
    other_controlled_clue,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::Type(add_plant), Layer::SetPt(six_six)])];

/// Matches other Clues you control on the battlefield dynamically while the effect lasts until end of turn.
fn other_controlled_clue(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_subtype(id, "Clue")
}

/// Adds the Creature card type in Layer 4.
fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Adds the Plant subtype in Layer 4.
fn add_plant(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Plant".into()]
}

/// Sets base power and toughness to 6/6 in Layer 7b.
fn six_six(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (6, 6)
}
