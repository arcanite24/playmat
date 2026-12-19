//! Squee's Revenge: "Choose a number. Flip a coin that many times or until you lose a flip, whichever comes first. If
//! you win all the flips, draw two cards for each flip."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SqueesRevenge.SqueesRevengeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let number = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}.", log::player(you), number));
    }
    for _ in 0..number {
        let chosen = choose_use(game, d, you, "Heads or tails?")?;
        let mut result = game.rng.next_boolean();
        if cards::any_replacement(game, cards::EventType::FlipCoins) {
            let mut ev = cards::Event {
                amount: i32::from(result),
                combat: chosen,
                source: Some(cx.source_id()),
                ..cards::Event::new(cards::EventType::FlipCoins, you)
            };
            if cards::replace_event(game, &mut ev, 0) {
                result = chosen;
            } else {
                result = ev.amount != 0;
            }
        }
        if log::kept(game) {
            let face = |b: bool| if b { "Heads" } else { "Tails" };
            let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
            let p = log::player(you);
            log::inform(game, format!("{} chose {}", p, face(chosen)));
            log::inform(game, format!("{} flipped {}{}", p, face(result), from));
            let outcome = if result == chosen { "won" } else { "lost" };
            log::inform(game, format!("{} {} the flip{}", p, outcome, from));
        }
        if result != chosen {
            return Some(());
        }
    }
    if number > 0 {
        draw(game, you, (2usize).saturating_mul(number as usize));
    }
    Some(())
}
