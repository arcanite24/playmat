//! Akki Lavarunner // Tok-Tok, Volcano Born:
//! - Front: "Whenever Akki Lavarunner deals damage to an opponent, flip it."
//! - Back: "If a red source would deal damage to a player, it deals that much damage plus 1 to that player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AkkiLavarunner.AkkiLavarunnerAbility",
        "new DealsCombatDamageToAPlayerTriggeredAbility(new FlipSourceEffect(new TokTokVolcanoBorn()), false)",
        any_batch,
    ),
    Handler::replacement(
        "AkkiLavarunner.TokTokVolcanoBornEffect",
        &[EventType::DamagePlayer],
        red_source,
        plus_one,
    ),
];

fn red_source(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 0 && ev.source.is_some_and(|s| game.colors(s).contains(&Color::R))
}

fn plus_one(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
