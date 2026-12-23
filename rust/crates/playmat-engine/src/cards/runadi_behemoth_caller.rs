//! Runadi, Behemoth Caller:
//! - "Whenever you cast a creature spell with mana value 5 or greater, that creature enters the battlefield with X
//!   additional +1/+1 counters on it, where X is its mana value minus 4."
//! - "Creatures you control with three or more +1/+1 counters on them have haste."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "RunadiBehemothCaller.RunadiBehemothCallerCounterEffect",
        &[EventType::EntersBattlefield],
        applies,
        replace,
    ),
    Handler::predicate("RunadiBehemothCaller.RunadiBehemothCallerPredicate", has_three_counters),
];

fn has_three_counters(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).counter("+1/+1") >= 3
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    cx.left(game, 1) > 0 && matches!(cx.targets.first(), Some((Target::Obj(o), _)) if *o == id)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        let extra = game.obj(id).def.mana_value() as i32 - 4;
        if extra > 0 {
            add_counters_by(game, id, "+1/+1", extra, Some(cx.controller));
        }
        cx.set_left(game, 0);
    }
    false
}
