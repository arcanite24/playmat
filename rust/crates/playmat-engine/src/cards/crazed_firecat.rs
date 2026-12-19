//! Crazed Firecat: "When this creature enters, flip a coin until you lose a flip. Put a +1/+1 counter on this creature
//! for each flip you won."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrazedFirecat.CrazedFirecatEffect", apply)];

/// Flips a coin (asking heads or tails each time, matching `PlayerImpl.flipCoins`) until the controller loses a flip,
/// then puts that many +1/+1 counters on the source if it is still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mut flips_won = 0;
    loop {
        let chosen = choose_use(game, d, you, "Heads or tails?")?;
        let mut result = game.rng.next_boolean();
        if cards::any_replacement(game, cards::EventType::FlipCoins) {
            let mut ev = cards::Event {
                amount: i32::from(result),
                combat: chosen,
                source: Some(src),
                ..cards::Event::new(cards::EventType::FlipCoins, you)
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
            let p = log::player(you);
            log::inform(game, format!("{} chose {}", p, name(chosen)));
            log::inform(game, format!("{} flipped {}{}", p, name(result), from));
            let outcome = if result == chosen { "won" } else { "lost" };
            log::inform(game, format!("{} {} the flip{}", p, outcome, from));
        }
        if result == chosen {
            flips_won += 1;
        } else {
            break;
        }
    }
    if flips_won > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, src, "+1/+1", flips_won, Some(you));
    }
    Some(())
}
