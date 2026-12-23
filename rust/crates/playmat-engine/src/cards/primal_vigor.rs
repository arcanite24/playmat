//! Primal Vigor: "If one or more tokens would be created, twice that many of those tokens are created instead.
//! If one or more +1/+1 counters would be put on a creature, twice that many +1/+1 counters are put on that creature
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "PrimalVigor.PrimalVigorTokenEffect",
        &[EventType::CreateToken],
        applies_token,
        replace_double,
    ),
    Handler::replacement(
        "PrimalVigor.PrimalVigorCounterEffect",
        &[EventType::AddCounters],
        applies_counter,
        replace_double,
    ),
];

fn applies_token(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 0
}

fn applies_counter(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    if ev.amount <= 0 || ev.counter.as_deref() != Some("+1/+1") {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    game.has_type(target, CardType::Creature)
}

fn replace_double(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
