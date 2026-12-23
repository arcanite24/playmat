//! Puca's Covenant: "Whenever a creature you control with a counter on it dies, you may return another target
//! permanent card with mana value less than or equal to the number of counters on that creature from your graveyard
//! to your hand. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("PucasCovenant.PucasCovenantPredicate", mv_le_died_counters)];

fn mv_le_died_counters(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game.resolving_item.as_ref() else { return false };
    let died = item
        .left
        .or_else(|| item.targets.first().and_then(|v| v.first()).and_then(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(died_id) = died else { return false };
    if died_id == id {
        return false;
    }
    let total_counters: i32 = game
        .watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == died_id && l.died)
        .map_or(0, |l| l.counters.iter().map(|(_, n)| *n).sum());
    game.obj(id).def.mana_value() as i32 <= total_counters
}
