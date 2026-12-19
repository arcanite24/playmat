//! Dralnu's Crusade: "Goblin creatures get +1/+1. All Goblins are black and are Zombies in addition to their other
//! creature types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "DralnusCrusade.DralnusCrusadeEffect",
    goblin_creature,
    Layer::Type(add_zombie),
)
.and_layers(&[Layer::Color(set_black)])];

/// Matches Goblin creatures on the battlefield while Dralnu's Crusade remains on the battlefield.
fn goblin_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && game.has_subtype(id, "Goblin")
}

/// Adds the Zombie subtype in Layer 4.
fn add_zombie(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Zombie".into()]
}

/// Sets color to black only in Layer 5.
fn set_black(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], true))
}
