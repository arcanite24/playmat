//! Personal Energy Shield: "Counter target spell that targets you or a permanent you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "PersonalEnergyShield.PersonalEnergyFieldPredicate",
    targets_you_or_yours,
)];

fn targets_you_or_yours(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()) else {
        return false;
    };
    item.targets.iter().flatten().any(|t| match t {
        Target::Player(p) => *p == you,
        Target::Obj(o) => game.obj(*o).zone == Zone::Battlefield && game.obj(*o).controller == you,
    })
}
