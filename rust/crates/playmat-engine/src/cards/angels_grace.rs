//! Angel's Grace: "Split second. You can't lose the game this turn and your opponents can't win the game this turn.
//! Until end of turn, damage that would reduce your life total to less than 1 reduces it to 1 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("AngelsGrace.AngelsGraceEffect", Rule::CantLoseOrWin(cant_lose_or_win)),
    Handler::replacement(
        "AngelsGrace.AngelsGraceReplacementEffect",
        &[EventType::DamageCausesLifeLoss],
        applies_damage,
        replace_damage,
    ),
];

fn cant_lose_or_win(_game: &Game, cx: &StaticCx, seat: Seat, wins: bool) -> bool {
    (seat == cx.controller) != wins
}

fn applies_damage(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let life = game.player(cx.controller).life;
    life > 0 && life - ev.amount < 1
}

fn replace_damage(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    if life > 0 && life - ev.amount < 1 {
        ev.amount = life - 1;
    }
    false
}
