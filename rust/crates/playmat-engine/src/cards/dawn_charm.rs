//! Dawn Charm: "Counter target spell that targets you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("DawnCharm.DawnCharmPredicate", targets_player)];

fn targets_player(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack.iter().any(|item| {
        item.card == id
            && item.ability.is_none()
            && item.targets.iter().flatten().any(|target| *target == Target::Player(you))
    })
}
