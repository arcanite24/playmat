//! Gorma, the Gullet: "Lifelink. Whenever another creature you control dies, put a +1/+1 counter on Gorma.
//! Nontoken creatures you control enter with an additional +1/+1 counter on them for each creature that died under
//! your control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GormaTheGullet.GormaTheGulletEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// Another nontoken creature entering under your control when at least one creature died under your control this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    id != cx.source
        && ev.player == cx.controller
        && !game.obj(id).token
        && game.has_type(id, CardType::Creature)
        && game.watch.died.contains(&cx.controller)
}

/// Add entering +1/+1 counters equal to the number of creatures that died under your control this turn.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    let num = game.watch.died.iter().filter(|c| **c == cx.controller).count() as i32;
    if num > 0 {
        add_entering_counters_by(game, id, "+1/+1", num, Some(cx.controller));
    }
    false
}
