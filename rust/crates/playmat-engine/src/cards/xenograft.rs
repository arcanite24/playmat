//! Xenograft: "As Xenograft enters the battlefield, choose a creature type. Each creature you control is the chosen
//! type in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Xenograft.XenograftAddSubtypeEffect",
    controlled_creature,
    Layer::Type(chosen_type),
)];

/// Matches creatures you control while Xenograft remains on the battlefield.
fn controlled_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// The creature type chosen as Xenograft entered (none chosen: nothing).
fn chosen_type(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<String> {
    game.obj(cx.source).chosen_type.iter().cloned().collect()
}
