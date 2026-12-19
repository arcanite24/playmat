//! Dungeon Delver: "Commander creatures you own have 'Room abilities of dungeons you own trigger an additional time.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DungeonDelver.DungeonDelverEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

/// `NUMBER_OF_TRIGGERS` whose source is a dungeon in the command zone that you own (a dungeon's only triggers are its
/// room abilities).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.source.is_some_and(|s| {
        let o = game.obj(s);
        o.zone == Zone::Command && o.owner == cx.controller && crate::card::dungeon(&o.def.name).is_some()
    })
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
