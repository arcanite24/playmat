//! Jeska, Thrice Reborn: "Jeska, Thrice Reborn enters the battlefield with a loyalty counter on it for each time
//! you've cast a commander from the command zone this game. +0: Choose target creature. Until your next turn, if that
//! creature would deal combat damage to one of your opponents, it deals triple that damage to that player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("JeskaThriceReborn.JeskaThriceRebornValue", commander_casts),
    Handler::replacement(
        "JeskaThriceReborn.JeskaThriceRebornEffect",
        &[EventType::DamagePlayer],
        applies,
        replace,
    )
    .until_your_next_turn(),
];

fn commander_casts(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).commander_casts.iter().map(|(_, n)| *n as i32).sum()
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.combat
        && ev.source.is_some()
        && cx.target_obj(game, 0) == ev.source
        && cx.opponent(ev.player)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(3);
    false
}
