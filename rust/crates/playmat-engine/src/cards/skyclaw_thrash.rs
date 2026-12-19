//! Skyclaw Thrash: "Whenever this creature attacks, flip a coin. If you win the flip, this creature gets +1/+1 and
//! gains flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkyclawThrash.SkyclawThrashEffect", apply)];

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
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(you);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    if result == chosen && cx.source_on_battlefield(game) {
        boost(game, src, 1, 1, Duration::EndOfTurn);
        grant(game, src, &AbilityDef::FlyingAbility);
    }
    Some(())
}
