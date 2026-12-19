//! Kjeldoran Royal Guard: "{T}: All combat damage that would be dealt to you by unblocked creatures this turn is
//! dealt to Kjeldoran Royal Guard instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KjeldoranRoyalGuard.KjeldoranRoyalGuardEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Combat damage that would be dealt to you by an unblocked attacking creature while Kjeldoran Royal Guard is on
/// the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !ev.combat || ev.player != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    if !matches!(
        game.step,
        Some(Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage | Step::EndCombat)
    ) {
        return false;
    }
    ev.source.is_some_and(|s| {
        let o = game.obj(s);
        o.zone == Zone::Battlefield && o.attacking.is_some() && !o.blocked && game.has_type(s, CardType::Creature)
    })
}

/// Redirects the combat damage to Kjeldoran Royal Guard.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, cx.source);
    true
}
