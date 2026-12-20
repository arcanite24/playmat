//! Weatherlight Compleated: "Flying. As long as Weatherlight Compleated has four or more phyresis counters on it, it's
//! a Phyrexian creature in addition to its other types. Whenever a creature you control dies, put a phyresis counter
//! on Weatherlight Compleated. Then draw a card if it has seven or more phyresis counters on it. If it doesn't, scry
//! 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "WeatherlightCompleated.WeatherlightCompleatedEffect",
    is_animated,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::Type(add_phyrexian)])];

/// Matches Weatherlight Compleated while it is on the battlefield with four or more phyresis counters.
fn is_animated(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("phyresis") >= 4
}

/// Adds the Creature card type in Layer 4.
fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Adds the Phyrexian subtype in Layer 4.
fn add_phyrexian(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Phyrexian".into()]
}
