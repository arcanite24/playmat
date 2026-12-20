//! Clown Car: "When this Vehicle enters, roll X six-sided dice. For each odd result, create a 1/1 white Clown Robot
//! artifact creature token. For each even result, put a +1/+1 counter on this Vehicle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ClownCar.ClownCarEffect", apply).tokens(&["ClownRobotToken"])];

/// Rolls X six-sided dice, creating a Clown Robot token for each odd result and putting a +1/+1 counter on Clown Car
/// for each even result.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }

    let mut rolls = x;
    if any_replacement(game, EventType::RollDice) {
        let mut ev = Event { amount: x, source: Some(src), ..Event::new(EventType::RollDice, controller) };
        if replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(1);
    }

    let mut odds = 0;
    let mut evens = 0;
    let mut best = 0;
    for _ in 0..rolls {
        let r = game.rng.next_int_bound(6) + 1;
        best = best.max(r);
        if r % 2 == 1 {
            odds += 1;
        } else {
            evens += 1;
        }
    }

    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, you, controller),
        _ => false,
    });
    for mut t in fired {
        t.x = best;
        game.pending.push(t);
    }

    if odds > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, odds);
            if d.stopped() {
                return None;
            }
        }
    }
    if evens > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, src, "+1/+1", evens, Some(controller));
    }
    Some(())
}
