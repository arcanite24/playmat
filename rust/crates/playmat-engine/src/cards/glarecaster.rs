//! Glarecaster: "Flying. {5}{W}: The next time damage would be dealt to Glarecaster and/or you this turn, that
//! damage is dealt to any target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Glarecaster.GlarecasterEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn redirect_target(game: &Game, cx: &StaticCx) -> Option<Target> {
    cx.target_obj(game, 0)
        .filter(|&o| game.obj(o).zone == Zone::Battlefield)
        .map(Target::Obj)
        .or_else(|| cx.target_player(0).map(Target::Player))
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 1) <= 0 || ev.amount <= 0 || redirect_target(game, cx).is_none() {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target == Some(cx.source),
        _ => false,
    }
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount;
    if amount <= 0 {
        return false;
    }
    ev.amount = 0;
    cx.set_left(game, 0);
    if let (Some(to), Some(src)) = (redirect_target(game, cx), ev.source) {
        deal_damage(game, src, to, amount, ev.combat);
    }
    true
}
