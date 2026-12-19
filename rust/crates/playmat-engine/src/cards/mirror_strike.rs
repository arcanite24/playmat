//! Mirror Strike: "All combat damage that would be dealt to you this turn by target unblocked creature is dealt to
//! its controller instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("MirrorStrike.MirrorStrikeEffect", &[EventType::DamagePlayer], applies, replace)];

/// Combat damage that would be dealt to you by the targeted creature while it is still on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.combat
        && ev.player == cx.controller
        && cx
            .target_obj(game, 0)
            .is_some_and(|t| game.obj(t).zone == Zone::Battlefield && ev.source == Some(t))
}

/// Redirects that combat damage to the creature's controller.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = cx.target_obj(game, 0).filter(|t| game.obj(*t).zone == Zone::Battlefield) else {
        return false;
    };
    let target_controller = game.obj(target).controller;
    if ev.amount > 0 {
        if log::kept(game) {
            let line = format!(
                "{}: redirected {} damage from {} to {}",
                game.obj(cx.source).name(),
                ev.amount,
                log::player(ev.player),
                log::player(target_controller)
            );
            log::inform(game, line);
        }
        game.damage_applied = Some(ev.applied.clone());
        let life = deal_damage(game, target, Target::Player(target_controller), ev.amount, ev.combat);
        if ev.combat && life > 0 {
            game.redirected_life.push(life);
        }
    }
    ev.amount = 0;
    true
}
