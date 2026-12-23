//! Samite Pilgrim: "Domain - {T}: Prevent the next X damage that would be dealt to target creature this turn,
//! where X is the number of basic land types among lands you control."

use super::*;
use crate::card::{Amount, Value};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SamitePilgrim.SamitePilgrimPreventDamageToTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(record_domain)];

/// Records your domain count as the remaining prevention shield and preserves the targeted creature.
fn record_domain(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let domain = game.value(&Amount::Of(Value::Domain), cx.controller, cx.source, 0);
    cx.set_left(game, domain);
    Some(cx.targets.to_vec())
}

/// Preventable damage to the targeted creature while shield remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && cx.left(game, 0) > 0
        && ev.kind == EventType::DamagePermanent
        && ev.target.is_some()
        && cx.target_obj(game, 0) == ev.target
}

/// Prevents up to the remaining shield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    false
}
