//! Mistfolk: `MistfolkPredicate` matches a spell on the stack that targets the source permanent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "Mistfolk.MistfolkPredicate",
    targets_source,
)];

fn targets_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    if game.obj(src).zone != Zone::Battlefield {
        return false;
    }
    let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) else {
        return false;
    };
    item.targets
        .iter()
        .flat_map(|g| g.iter())
        .any(|t| matches!(t, Target::Obj(o) if *o == src))
}
