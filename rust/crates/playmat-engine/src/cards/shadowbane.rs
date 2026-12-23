//! Shadowbane: "The next time a source of your choice would deal damage to you and/or creatures you control this
//! turn, prevent that damage. If damage from a black source is prevented this way, you gain that much life."
//! (`ShadowbanePreventionEffect`)

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Shadowbane.ShadowbanePreventionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_source)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 1) <= 0 {
        return false;
    }
    if !cx.targets.first().is_some_and(|(t, _)| Some(*t) == ev.source.map(Target::Obj)) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|id| {
            let o = game.obj(id);
            o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_type(id, CardType::Creature)
        }),
        _ => false,
    }
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    if prevented > 0 {
        if let Some((Target::Obj(chosen), _)) = cx.targets.first() {
            if game.colors(*chosen).contains(&Color::B) {
                gain_life(game, cx.controller, prevented);
            }
        }
    }
    false
}
