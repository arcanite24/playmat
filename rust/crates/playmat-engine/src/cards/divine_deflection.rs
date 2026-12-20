//! Divine Deflection: "Prevent the next X damage that would be dealt to you and/or permanents you control this turn.
//! If damage is prevented this way, Divine Deflection deals that much damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DivineDeflection.DivineDeflectionPreventDamageTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])
.on_start(record_x)];

/// Records the spell's X as the remaining prevention shield and preserves its chosen target.
fn record_x(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    cx.set_left(game, x);
    Some(cx.targets.to_vec())
}

/// Preventable damage to you or a permanent you control while shield remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 0) <= 0 {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => {
            ev.target.is_some_and(|t| game.obj(t).zone == Zone::Battlefield && game.obj(t).controller == cx.controller)
        }
        _ => false,
    }
}

/// Prevents up to the remaining X damage, then Divine Deflection deals that much noncombat damage to the target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        let target = cx
            .target_obj(game, 0)
            .filter(|&o| game.obj(o).zone == Zone::Battlefield)
            .map(Target::Obj)
            .or_else(|| cx.target_player(0).map(Target::Player));
        if let Some(to) = target {
            deal_damage(game, cx.source, to, prevented, false);
        }
    }
    false
}
