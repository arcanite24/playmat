//! Everybody Lives!: "All creatures gain hexproof and indestructible until end of turn. Players gain hexproof until
//! end of turn. Players can't lose life this turn and players can't lose the game or win the game this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "EverybodyLives.EverybodyLivesPlayerEffect",
        &[EventType::LoseLife],
        applies_any,
        prevent_life_loss,
    )
    .on_start(grant_players_hexproof),
    Handler::rule(
        "EverybodyLives.EverybodyLivesCantLoseOrWinGameEffect",
        Rule::CantLoseOrWin(always_true),
    ),
];

fn grant_players_hexproof(
    game: &mut Game,
    _d: &mut dyn Decider,
    _cx: &StaticCx,
) -> Option<Vec<(Target, u32)>> {
    let turn = game.turn;
    for seat in 0..game.seats() {
        game.player_mut(seat).hexproof_turn = Some(turn);
    }
    Some(Vec::new())
}

fn applies_any(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    true
}

fn prevent_life_loss(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 0;
    true
}

fn always_true(_game: &Game, _cx: &StaticCx, _seat: Seat, _wins: bool) -> bool {
    true
}
