//! Vorinclex, Monstrous Raider: "Trample, haste. If you would put one or more counters on a permanent or player, put
//! twice that many of each of those kinds of counters on that permanent or player instead. If an opponent would put
//! one or more counters on a permanent or player, they put half that many of each of those kinds of counters on
//! that permanent or player instead, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "VorinclexMonstrousRaider.VorinclexMonstrousRaiderEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)
.args(&["bool"])];

/// counters put on a permanent (the engine's `ADD_COUNTERS` is a permanent's) by you (`true`) or an opponent (`false`)
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.target.is_none() {
        return false;
    }
    let for_controller = cx.args.first().map(|a| a.trim()) != Some("false");
    if for_controller {
        ev.player == cx.controller
    } else {
        ev.player != cx.controller
    }
}

/// twice as many by you (`CardUtil.overflowMultiply`), half as many (rounded down) by an opponent
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let for_controller = cx.args.first().map(|a| a.trim()) != Some("false");
    if for_controller {
        ev.amount = ev.amount.saturating_mul(2);
    } else {
        ev.amount = ev.amount.div_euclid(2);
    }
    false
}
