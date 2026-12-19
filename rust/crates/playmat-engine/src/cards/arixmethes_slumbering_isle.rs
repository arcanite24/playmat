//! Arixmethes, Slumbering Isle: "Arixmethes enters tapped with five slumber counters on it.
//! As long as Arixmethes has a slumber counter on it, it's a land.
//! Whenever you cast a spell, you may remove a slumber counter from Arixmethes. {T}: Add {G}{U}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ArixmethesSlumberingIsle.ArixmethesIsLandEffect",
    is_slumbering,
    Layer::SetCardTypes(land_only),
)
.and_layers(&[Layer::SetSubTypes(no_subtypes)])];

/// Applies to Arixmethes while it is on the battlefield with at least one slumber counter on it.
fn is_slumbering(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("slumber") > 0
}

/// Replaces all card types with Land (layer 4).
fn land_only(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Land])
}

/// Removes all subtypes (layer 4).
fn no_subtypes(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<String>> {
    Some(Vec::new())
}
