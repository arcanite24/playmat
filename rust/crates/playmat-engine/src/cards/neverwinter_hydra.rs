//! Neverwinter Hydra: "As Neverwinter Hydra enters, roll X d6. It enters with a number of +1/+1 counters on it equal
//! to the total of those results. Trample. Ward {4}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeverwinterHydra.NeverwinterHydraEffect", apply)];

/// Rolls X six-sided dice (respecting RollDice replacement) and adds the total as entering +1/+1 counters.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let controller = cx.controller();
    let amount = game.obj(src).cast_x;
    if amount <= 0 {
        return Some(());
    }
    let mut rolls = amount;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: rolls,
            source: Some(src),
            ..cards::Event::new(cards::EventType::RollDice, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(0);
    }
    if rolls <= 0 {
        return Some(());
    }
    let mut results: Vec<i32> = (0..rolls).map(|_| game.rng.next_int_bound(6) + 1).collect();
    if results.len() > amount as usize {
        results.sort_unstable_by(|a, b| b.cmp(a));
        results.truncate(amount as usize);
    }
    let total: i32 = results.iter().sum();
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, you, controller),
        _ => false,
    });
    for mut t in fired {
        t.x = total;
        game.pending.push(t);
    }
    if total > 0 {
        add_entering_counters_by(game, src, "+1/+1", total, Some(controller));
    }
    Some(())
}
