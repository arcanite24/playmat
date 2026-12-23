//! Torchling: "{R}: Change the target of target spell that targets only Torchling."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("Torchling.TorchlingPredicate", matches)];

fn matches(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) else {
        return false;
    };
    item.targets.iter().any(|group| group.len() == 1 && group[0] == Target::Obj(src))
}
