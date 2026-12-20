//! Stitch in Time: "Flip a coin. If you win the flip, take an extra turn after this one."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StitchInTime.StitchInTimeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let chosen = choose_use(game, d, you, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if any_replacement(game, EventType::FlipCoins) {
        let mut ev = Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(cx.source_id()),
            ..Event::new(EventType::FlipCoins, you)
        };
        if replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    let won = result == chosen;
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(you);
        log::inform(game, format!("{p} chose {}", name(chosen)));
        log::inform(game, format!("{p} flipped {}{from}", name(result)));
        let outcome = if won { "won" } else { "lost" };
        log::inform(game, format!("{p} {outcome} the flip{from}"));
    }
    if won {
        game.extra_turns.push(you);
    }
    Some(())
}
