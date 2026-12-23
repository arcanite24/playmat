//! Temper: "Prevent the next X damage that would be dealt to target creature this turn. For each 1 damage
//! prevented this way, put a +1/+1 counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Temper.TemperPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["text", "text"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.amount <= 0 {
        return false;
    }
    let initial = game.obj(cx.source).cast_x;
    if cx.left(game, initial) <= 0 {
        return false;
    }
    cx.target_obj(game, 0).is_some_and(|t| ev.target == Some(t))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let initial = game.obj(cx.source).cast_x;
    let left = cx.left(game, initial);
    let prevented = cx.prevent(ev, left);
    if prevented > 0 {
        cx.set_left(game, left - prevented);
        if let Some(target) = cx.target_obj(game, 0)
            && game.obj(target).zone == Zone::Battlefield
        {
            add_counters_by(game, target, "+1/+1", prevented, Some(cx.controller));
        }
    }
    false
}
