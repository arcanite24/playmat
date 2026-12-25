//! Gravebane Zombie: "If Gravebane Zombie would die, put Gravebane Zombie on top of its owner's library instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GravebaneZombie.GravebaneZombieEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::ZoneChange
        && ev.target == Some(cx.source)
        && ev.from == Some(Zone::Battlefield)
        && ev.to == Some(Zone::Graveyard)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let id = cx.source;
    let owner = game.obj(id).owner;
    game.move_to(id, Zone::Library);
    game.player_mut(owner).library.retain(|&c| c != id);
    game.player_mut(owner).library.insert(0, id);
    ev.to = ev.from;
    true
}
