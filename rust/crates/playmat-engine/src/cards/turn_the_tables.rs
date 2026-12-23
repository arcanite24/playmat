//! Turn the Tables: "All combat damage that would be dealt to you this turn is dealt to target attacking creature
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TurnTheTables.TurnTheTablesEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.combat
        && ev.player == cx.controller
        && ev.amount > 0
        && cx.target_obj(game, 0).is_some_and(|t| game.obj(t).zone == Zone::Battlefield)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = cx.target_obj(game, 0) else { return false };
    let amount = ev.amount;
    ev.amount = 0;
    if let Some(src) = ev.source {
        deal_damage(game, src, Target::Obj(target), amount, ev.combat);
    }
    true
}
