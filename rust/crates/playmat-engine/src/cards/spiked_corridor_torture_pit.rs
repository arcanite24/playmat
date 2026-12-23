//! Spiked Corridor // Torture Pit:
//! "If a source you control would deal noncombat damage to an opponent, it deals that much damage plus 2 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SpikedCorridorTorturePit.TorturePitEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && !ev.combat
        && cx.opponent(ev.player)
        && ev.source.is_some_and(|s| game.obj(s).controller == cx.controller)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(2);
    false
}
