//! Vigor: "Trample. If damage would be dealt to another creature you control, prevent that damage. Put a +1/+1 counter
//! on that creature for each 1 damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Vigor.VigorEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    target != cx.source
        && game.obj(target).zone == Zone::Battlefield
        && game.obj(target).controller == cx.controller
        && game.has_type(target, CardType::Creature)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(target) = ev.target {
            if game.obj(target).zone == Zone::Battlefield {
                add_counters_by(game, target, "+1/+1", prevented, Some(cx.controller));
            }
        }
    }
    false
}
