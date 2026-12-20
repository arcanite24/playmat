//! Cantonica Casino: "{T}: Roll two six-sided dice. If you roll doubles, gain 10 life. Otherwise, you lose 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CantonicaCasino.CantonicaCasinoEffect", apply)];

/// Rolls two d6 in a single roll event; doubles gains 10 life, otherwise loses 1 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut rolls = 2;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: 2,
            source: Some(cx.source_id()),
            ..cards::Event::new(cards::EventType::RollDice, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(2);
    }
    let mut results = Vec::with_capacity(rolls as usize);
    for _ in 0..rolls {
        results.push(game.rng.next_int_bound(6) + 1);
    }
    let max_roll = results.iter().copied().max().unwrap_or(0);
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = max_roll;
        game.pending.push(t);
    }
    // Keep the top two results if a replacement effect added extra dice.
    results.sort_unstable_by(|a, b| b.cmp(a));
    if results.len() >= 2 && results[0] == results[1] {
        gain_life(game, you, 10);
    } else {
        lose_life_by(game, you, 1, Some(cx.source_id()), false);
    }
    Some(())
}
