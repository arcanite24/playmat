//! Search for Glory: "Search your library for a snow permanent card, a legendary card, or a Saga card, reveal it,
//! put it into your hand, then shuffle. You gain 1 life for each {S} spent to cast this spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("SearchForGlory.SearchForGloryPredicate", matches),
    Handler::value("SnowManaSpentValue", snow_mana_spent),
];

/// Matches a snow permanent card, a legendary card, or a Saga card.
fn matches(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let is_permanent = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Land,
        CardType::Planeswalker,
    ]
    .into_iter()
    .any(|t| game.has_type(id, t));
    (is_permanent && game.is_snow(id))
        || game.has_supertype(id, "LEGENDARY")
        || game.has_subtype(id, "Saga")
}

/// Returns the amount of snow mana spent to cast the spell or activate the source ability.
fn snow_mana_spent(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.obj(source).snow_spent as i32
}
