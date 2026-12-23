//! Sawhorn Nemesis: "As Sawhorn Nemesis enters the battlefield, choose a player. If a source would deal damage to
//! the chosen player or a permanent they control, it deals double that damage instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SawhornNemesis.SawhornNemesisEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(chosen) = game.obj(cx.source).chosen_player else { return false };
    match ev.kind {
        EventType::DamagePlayer => ev.player == chosen,
        EventType::DamagePermanent => ev.target.is_some_and(|t| game.obj(t).controller == chosen),
        _ => false,
    }
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
