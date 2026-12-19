//! Elvish Impersonators: "As Elvish Impersonators enters, roll a six-sided die twice. Its base power becomes the
//! first result and its base toughness becomes the second result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElvishImpersonators.ElvishImpersonatorsEffect", apply)];

/// Rolls two six-sided dice (firing roll replacement and trigger events) and sets the source's base power and
/// toughness to the first and second results.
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
    let first = results[0];
    let second = results[1];
    let at = game.timestamp();
    let ob = game.obj_mut(cx.source_id());
    ob.base_pt = Some((first, second));
    ob.base_pt_at = at;
    Some(())
}
