//! Lae'zel, Vlaakith's Champion: "If you would put one or more counters on a creature or planeswalker you control or
//! on yourself, put that many plus one of each of those kinds of counters on that permanent or player instead. Choose a
//! Background."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LaezelVlaakithsChampion.LaezelVlaakithsChampionEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)];

/// Counters put by you on yourself (`target` is `None`) or on a creature or planeswalker you control (on the
/// battlefield or entering).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::AddCounters || ev.amount <= 0 || ev.player != cx.controller {
        return false;
    }
    let Some(id) = ev.target else {
        return true;
    };
    let o = game.obj(id);
    (o.zone == Zone::Battlefield || game.entering_obj == Some(id))
        && o.controller == cx.controller
        && (game.has_type(id, CardType::Creature) || game.has_type(id, CardType::Planeswalker))
}

/// Adds one more counter of that kind.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
