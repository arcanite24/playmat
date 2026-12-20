//! Reverberation: "All damage that would be dealt this turn by target sorcery spell is dealt to that spell's
//! controller instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Reverberation.ReverberationEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Positive damage from the targeted sorcery spell while it remains the same object on the stack.
/// Note: Java's `ReverberationEffect.applies` omitted checking `event.getSourceId()`, which is enforced here to
/// match the card text.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some((Target::Obj(spell), zcc)) = cx.targets.first() else { return false };
    ev.amount > 0
        && ev.source == Some(*spell)
        && game.obj(*spell).zcc == *zcc
        && game.obj(*spell).zone == Zone::Stack
}

/// Deal that damage to the sorcery spell's controller instead.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some((Target::Obj(spell), zcc)) = cx.targets.first() else { return false };
    if game.obj(*spell).zcc != *zcc || game.obj(*spell).zone != Zone::Stack {
        return false;
    }
    let Some(source) = ev.source else { return false };
    let target_controller = game
        .resolving_item
        .as_ref()
        .filter(|i| i.card == *spell && i.ability.is_none() && i.delayed.is_none())
        .or_else(|| game.stack.iter().rev().find(|i| i.card == *spell && i.ability.is_none() && i.delayed.is_none()))
        .map_or(game.obj(*spell).controller, |i| i.controller);
    game.damage_applied = Some(ev.applied.clone());
    let life = deal_damage(game, source, Target::Player(target_controller), ev.amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    true
}
