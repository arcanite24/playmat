//! Aegis of Honor: "{1}: The next time an instant or sorcery spell would deal damage to you this turn, that spell
//! deals that damage to its controller instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("AegisOfHonor.AegisOfHonorEffect", &[EventType::DamagePlayer], applies, replace)];

/// Returns the controller of `id` if it is an instant or sorcery spell (on the stack or LKI from resolving).
fn instant_or_sorcery_spell_controller(game: &Game, id: ObjId) -> Option<Seat> {
    if let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) {
        if game.has_type(id, CardType::Instant) || game.has_type(id, CardType::Sorcery) {
            return Some(item.controller);
        }
        return None;
    }
    if game.stack.iter().any(|i| i.card == id && i.ability.is_some()) {
        return None;
    }
    let o = game.obj(id);
    if matches!(o.zone, Zone::Stack | Zone::Graveyard | Zone::Exile)
        && !o.token
        && (game.has_type(id, CardType::Instant) || game.has_type(id, CardType::Sorcery))
    {
        return Some(o.controller);
    }
    None
}

/// The next instant or sorcery spell damage that would be dealt to you this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0
        && ev.player == cx.controller
        && ev.source.is_some_and(|s| instant_or_sorcery_spell_controller(game, s).is_some())
}

/// Redirects that spell's damage to its controller and consumes the one-shot replacement.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(s) = ev.source else { return false };
    let Some(target_player) = instant_or_sorcery_spell_controller(game, s) else { return false };
    cx.set_left(game, 0);
    if ev.amount > 0 {
        if log::kept(game) {
            let line = format!(
                "{}: redirected {} damage from {} to {}",
                game.obj(cx.source).name(),
                ev.amount,
                log::player(ev.player),
                log::player(target_player)
            );
            log::inform(game, line);
        }
        game.damage_applied = Some(ev.applied.clone());
        let life = deal_damage(game, s, Target::Player(target_player), ev.amount, ev.combat);
        if ev.combat && life > 0 {
            game.redirected_life.push(life);
        }
    }
    ev.amount = 0;
    true
}
