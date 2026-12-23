//! Vassal's Duty: "{1}: The next 1 damage that would be dealt to target legendary creature you control this turn is
//! dealt to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "VassalsDuty.VassalsDutyPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.preventable
        && cx.left(game, 1) > 0
        && ev.target.is_some()
        && cx.target_obj(game, 0) == ev.target
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 1);
    let prevented = cx.prevent(ev, left);
    if prevented <= 0 {
        return false;
    }
    cx.set_left(game, left - prevented);
    let source = ev.source.unwrap_or(cx.source);
    deal_damage(game, source, Target::Player(cx.controller), prevented, ev.combat);
    ev.amount == 0
}
