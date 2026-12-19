//! Circuits Act: "Roll three six-sided dice. For each different result, create a 1/1 white Clown Robot artifact
//! creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CircuitsAct.CircuitsActEffect", apply).tokens(&["ClownRobotToken"])];

/// Rolls three d6 in one batch and creates one Clown Robot token for each distinct result.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let source = cx.source_id();
    let mut rolls = 1;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: 1,
            source: Some(source),
            ..cards::Event::new(cards::EventType::RollDice, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(1);
    }
    let mut distinct = Vec::new();
    let mut best = 0;
    for _ in 0..(3 * rolls) {
        let r = game.rng.next_int_bound(6) + 1;
        best = best.max(r);
        if !distinct.contains(&r) {
            distinct.push(r);
        }
    }
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = best;
        game.pending.push(t);
    }
    if !distinct.is_empty() {
        cx.create_tokens(game, d, &cx.tokens[0], distinct.len() as i32);
    }
    Some(())
}
