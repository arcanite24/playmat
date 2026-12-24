//! Curse of Leeches: "As this permanent transforms into Curse of Leeches, attach it to a player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "CurseOfLeeches.CurseOfLeechesEffect",
    &[EventType::Transforming],
    is_transforming_source,
    attach_to_player,
)];

fn is_transforming_source(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::Transforming && ev.target == Some(cx.source)
}

fn attach_to_player(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let players: Vec<Seat> = (0..game.seats()).collect();
    loop {
        match ask(game, d, cx.controller, &Query::Target { players: players.clone(), objs: Vec::new(), required: true })
        {
            Answer::Player(player) if players.contains(&player) => {
                game.attach_to_player(cx.source, player);
                return Some(false);
            }
            Answer::Stop => return None,
            _ if d.stopped() => return None,
            _ => {}
        }
    }
}
