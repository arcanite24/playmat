//! Modify Memory: "Exchange control of two target creatures controlled by different players. If you control neither
//! creature, draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("ModifyMemory.ModifyMemoryCondition", control_neither),
    Handler::target(
        "ModifyMemory.ModifyMemoryTarget",
        "new TargetPermanent(2, 2, StaticFilters.FILTER_PERMANENT_CREATURE, false)",
        different_controllers,
    ),
];

fn control_neither(game: &Game, you: Seat, _source: ObjId) -> bool {
    let Some(item) = game.resolving_item.as_ref() else { return false };
    item.targets
        .iter()
        .flatten()
        .filter_map(|t| match t {
            Target::Obj(o) => Some(*o),
            Target::Player(_) => None,
        })
        .all(|o| game.obj(o).controller != you)
}

fn different_controllers(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    !game.chosen_before.iter().any(|t| match t {
        Target::Obj(o) => *o != id && game.obj(*o).controller == ctrl,
        Target::Player(_) => false,
    })
}
