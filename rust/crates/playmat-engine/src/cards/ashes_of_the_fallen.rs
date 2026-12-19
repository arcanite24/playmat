//! Ashes of the Fallen: "As Ashes of the Fallen enters, choose a creature type. Each creature card in your graveyard
//! has the chosen creature type in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AshesOfTheFallen.AshesOfTheFallenEffect",
    affects,
    Layer::Type(chosen_type),
)
.in_any_zone()];

/// Matches creature cards in your graveyard while Ashes of the Fallen is on the battlefield with a chosen type.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.chosen_type.is_none() {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Graveyard && o.owner == cx.controller && game.has_type(id, CardType::Creature)
}

/// Adds the creature type chosen as Ashes of the Fallen entered (layer 4).
fn chosen_type(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<String> {
    game.obj(cx.source).chosen_type.iter().cloned().collect()
}
