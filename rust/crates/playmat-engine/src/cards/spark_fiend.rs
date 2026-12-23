//! Spark Fiend: "When Spark Fiend enters, roll two six-sided dice. If you rolled 2, 3, or 12, sacrifice Spark Fiend.
//! If you rolled 7 or 11, don't roll dice for Spark Fiend during any of your following upkeeps. If you rolled any
//! other total, note that total."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SparkFiend.SparkFiendEffect", apply),
    Handler::effect("SparkFiend.SparkFiendUpkeepEffect", upkeep),
];

/// Rolls two d6 respecting `RollDice` replacements and triggers; returns the sum (or `None` if replaced away).
fn roll_two_d6(game: &mut Game, you: Seat, src: ObjId) -> Option<i32> {
    let mut rolls = 2;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: 2,
            source: Some(src),
            ..cards::Event::new(cards::EventType::RollDice, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return None;
        }
        rolls = ev.amount.max(2);
    }
    let mut results = Vec::with_capacity(rolls as usize);
    for _ in 0..rolls {
        results.push(game.rng.next_int_bound(6) + 1);
    }
    let max_roll = results.iter().copied().max().unwrap_or(0);
    let total: i32 = results.iter().sum();
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = max_roll;
        game.pending.push(t);
    }
    Some(total)
}

/// Rolls two d6 (respecting RollDice replacements and triggers) and sacrifices Spark Fiend on 2/3/12, clears the
/// noted roll on 7/11, or notes the total otherwise.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(total) = roll_two_d6(game, you, src) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    match total {
        2 | 3 | 12 => {
            sacrifice(game, src);
        }
        7 | 11 => {
            let o = game.obj_mut(src);
            o.marks.retain(|m| !m.starts_with("roll counter "));
            o.marks.push("roll counter 0".into());
            o.add_info("roll counter", "");
        }
        _ => {
            let o = game.obj_mut(src);
            o.marks.retain(|m| !m.starts_with("roll counter "));
            o.marks.push(format!("roll counter {total}"));
            o.add_info("roll counter", &format!("Noted roll: {total}"));
        }
    }
    Some(())
}

/// Upkeep trigger: if a nonzero roll is noted, roll two d6; sacrifice on 7, clear the noted roll on a match.
fn upkeep(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let noted: Option<i32> = game
        .obj(src)
        .marks
        .iter()
        .find_map(|m| m.strip_prefix("roll counter ").and_then(|v| v.parse().ok()));
    let Some(target) = noted.filter(|&n| n != 0) else {
        return Some(());
    };
    let Some(total) = roll_two_d6(game, cx.controller(), src) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if total == 7 {
        sacrifice(game, src);
    } else if total == target {
        let o = game.obj_mut(src);
        o.marks.retain(|m| !m.starts_with("roll counter "));
        o.marks.push("roll counter 0".into());
        o.add_info("roll counter", "");
    }
    Some(())
}
