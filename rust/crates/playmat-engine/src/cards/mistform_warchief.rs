//! Mistform Warchief: "Creature spells you cast that share a creature type with Mistform Warchief cost {1} less to
//! cast. {T}: Mistform Warchief becomes the creature type of your choice until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "MistformWarchief.MistformWarchiefPredicate",
    shares_creature_type,
)];

/// True when the spell shares a creature type with this permanent.
fn shares_creature_type(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    super::invasion_of_new_capenna::share_creature_types(game, src, id)
}
