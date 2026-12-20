//! Arwen, Weaver of Hope: "Each other creature you control enters the battlefield with a number of additional +1/+1
//! counters on it equal to Arwen, Weaver of Hope's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ArwenWeaverOfHope.ArwenWeaverOfHopeEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// Another creature entering under your control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    id != cx.source && ev.player == cx.controller && game.has_type(id, CardType::Creature)
}

/// Adds +1/+1 counters equal to Arwen's toughness while Arwen is on the battlefield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(id) = ev.target else { return false };
    let toughness = game.power_toughness(cx.source).1;
    if toughness > 0 {
        add_counters_by(game, id, "+1/+1", toughness, Some(cx.controller));
    }
    false
}
