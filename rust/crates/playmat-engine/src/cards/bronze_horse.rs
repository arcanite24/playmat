//! Bronze Horse: "As long as you control another creature, prevent all damage that would be dealt to Bronze Horse by
//! spells that target it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BronzeHorse.BronzeHorsePreventionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.target != Some(cx.source) {
        return false;
    }
    let another_creature = game.battlefield.iter().copied().any(|id| {
        id != cx.source && game.obj(id).controller == cx.controller && game.has_type(id, CardType::Creature)
    });
    if !another_creature {
        return false;
    }
    let Some(src) = ev.source else { return false };
    game.stack.iter().any(|item| {
        item.ability.is_none()
            && item.card == src
            && item.targets.iter().flatten().any(|t| *t == Target::Obj(cx.source))
    })
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
