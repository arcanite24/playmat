//! Impulsive Maneuvers: "Whenever a creature attacks, flip a coin. If you win the flip, the next time that creature
//! would deal combat damage this turn, it deals double that damage instead. If you lose the flip, the next time that
//! creature would deal combat damage this turn, prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ImpulsiveManeuvers.ImpulsiveManeuversEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// State stored in `game.static_amounts`: 0 = consumed/unset, 1 = lost flip (prevent), 2 = won flip (double).
const LOST: i32 = 1;
const WON: i32 = 2;

/// Winnable coin flip matching XMage's `PlayerImpl.flipCoin(source, game, true)`.
fn flip_coin_winnable(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(controller);
        log::inform(game, format!("{p} chose {}", name(chosen)));
        log::inform(game, format!("{p} flipped {}{from}", name(result)));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{p} {outcome} the flip{from}"));
    }
    Some(result == chosen)
}

/// Flips a coin as the trigger resolves and records the outcome for this effect instance.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let won = flip_coin_winnable(game, d, cx.controller, cx.source)?;
    cx.set_left(game, if won { WON } else { LOST });
    Some(cx.targets.to_vec())
}

/// Next preventable combat damage (> 0) dealt by the attacking creature while this effect has not been consumed.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 0) != 0
        && ev.amount > 0
        && cx.preventable(ev, true)
        && cx.target_obj(game, 0).is_some_and(|o| ev.source == Some(o))
}

/// Doubles combat damage if the flip was won, or prevents it if lost, then consumes this effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let state = cx.left(game, 0);
    cx.set_left(game, 0);
    if state == WON {
        ev.amount = ev.amount.saturating_mul(2);
        false
    } else if state == LOST {
        cx.prevent(ev, i32::MAX);
        true
    } else {
        false
    }
}
