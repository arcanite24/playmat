//! Sokrates, Athenian Teacher: "Defender. Sokrates, Athenian Teacher has hexproof as long as it's untapped.
//! Sokratic Dialogue - {T}: Until end of turn, target creature gains 'If this creature would deal combat damage to a
//! player, prevent that damage. This creature's controller and that player each draw half that many cards, rounded
//! down.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SokratesAthenianTeacher.SokratesAthenianTeacherEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true) && ev.source == Some(cx.source)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let half = (ev.amount.max(0) / 2) as usize;
    cx.prevent(ev, i32::MAX);
    if half > 0 {
        draw(game, cx.controller, half);
        draw(game, ev.player, half);
    }
    false
}
