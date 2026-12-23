//! The Peregrine Dynamo: "{1}, {T}: Copy target activated or triggered ability you control from another
//! legendary source that's not a commander. You may choose new targets for the copy."
//! (`ThePeregrineDynamoPredicate`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "ThePeregrineDynamo.ThePeregrineDynamoPredicate",
    other_legendary_noncommander_ability,
)];

fn other_legendary_noncommander_ability(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game.stack.iter().find(|s| s.card == id && s.ability.is_some()) else {
        return false;
    };
    let src = item.card;
    if Some(src) == source {
        return false;
    }
    let o = game.obj(src);
    let legendary = game.has_supertype(src, "LEGENDARY")
        || o.def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("LEGENDARY"));
    legendary && !o.is_commander
}
