//! Hindering Light: "Counter target spell that targets you or a permanent you control. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("HinderingLight.HinderingLightPredicate", targets_you_or_controlled)];

fn targets_you_or_controlled(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack
        .iter()
        .filter(|i| i.card == id && i.ability.is_none())
        .any(|i| {
            i.targets.iter().flatten().any(|t| match t {
                Target::Player(p) => *p == you,
                Target::Obj(o) => game.obj(*o).zone == Zone::Battlefield && game.obj(*o).controller == you,
            })
        })
}
