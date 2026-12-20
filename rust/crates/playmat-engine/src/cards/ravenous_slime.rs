//! Ravenous Slime: "Ravenous Slime can't be blocked by creatures with power 2 or less. If a creature an opponent
//! controls would die, instead exile it and put a number of +1/+1 counters equal to that creature's power on
//! Ravenous Slime."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RavenousSlime.RavenousSlimeEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// `ZONE_CHANGE` of a creature an opponent controls from the battlefield to the graveyard
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    ev.from == Some(Zone::Battlefield)
        && ev.to == Some(Zone::Graveyard)
        && game.has_type(id, CardType::Creature)
        && cx.opponent(game.obj(id).controller)
}

/// Exiles the dying creature instead and puts +1/+1 counters equal to its power on Ravenous Slime
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    let power = game.power_toughness(id).0.max(0);
    ev.to = Some(Zone::Exile);
    if power > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "+1/+1", power, Some(cx.controller));
    }
    false
}
