//! Soltari Guerrillas: "{0}: The next time Soltari Guerrillas would deal combat damage to an opponent this turn, it
//! deals that damage to target creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SoltariGuerrillas.SoltariGuerrillasReplacementEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0
        && cx.preventable(ev, true)
        && ev.source == Some(cx.source)
        && cx.opponent(ev.player)
        && cx.target_obj(game, 0).is_some_and(|t| game.obj(t).zone == Zone::Battlefield)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        cx.set_left(game, 0);
        if let Some(target) = cx.target_obj(game, 0) {
            if let Some(src) = ev.source {
                deal_damage(game, src, Target::Obj(target), prevented, ev.combat);
            }
        }
    }
    false
}
