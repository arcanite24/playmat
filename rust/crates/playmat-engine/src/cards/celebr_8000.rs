//! Celebr-8000: "At the beginning of combat on your turn, roll two six-sided dice. For each result of 1, Celebr-8000
//! gets +1/+1 until end of turn. For each other result, it gains the indicated ability until end of turn. If you
//! rolled doubles, it also gains double strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Celebr8000.Celebr8000Effect", apply)];

/// Applies a single d6 result to the source permanent until end of turn.
fn apply_roll(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx, roll: i32) {
    let src = cx.source_id();
    let zcc = cx.source.1;
    let grant = |game: &mut Game, ability: AbilityDef| {
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: src,
            zcc,
            ability,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    };
    match roll {
        1 => {
            let e = EffectDef::BoostSourceEffect {
                power: crate::card::Amount::Fixed(1),
                toughness: crate::card::Amount::Fixed(1),
                duration: crate::card::Duration::EndOfTurn,
            };
            cx.run(game, d, &[e]);
        }
        2 => grant(game, AbilityDef::MenaceAbility),
        3 => grant(game, AbilityDef::VigilanceAbility),
        4 => grant(game, AbilityDef::LifelinkAbility),
        5 => grant(game, AbilityDef::FlyingAbility),
        6 => grant(game, AbilityDef::IndestructibleAbility),
        _ => {}
    }
}

/// Rolls two d6 in a single roll event and grants the corresponding boosts/abilities (plus double strike on doubles).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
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
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    results.sort_unstable_by(|a, b| b.cmp(a));
    if results.len() >= 2 {
        let (r1, r2) = (results[0], results[1]);
        apply_roll(game, d, cx, r1);
        apply_roll(game, d, cx, r2);
        if r1 == r2 {
            Arc::make_mut(&mut game.grants).push(crate::state::Grant {
                target: cx.source_id(),
                zcc: cx.source.1,
                ability: AbilityDef::DoubleStrikeAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
    }
    Some(())
}
