//! Frenetic Efreet: "Flip a coin. If you win the flip, Frenetic Efreet phases out. If you lose the flip,
//! sacrifice Frenetic Efreet."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FreneticEfreet.FreneticEfreetEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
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
        let side = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(you);
        log::inform(game, format!("{} chose {}", p, side(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, side(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if result == chosen {
        phase_out(game, src);
    } else {
        sacrifice(game, src);
    }
    Some(())
}
