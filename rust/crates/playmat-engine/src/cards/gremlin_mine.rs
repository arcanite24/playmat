//! Gremlin Mine:
//! - "{1}, {T}, Sacrifice Gremlin Mine: Gremlin Mine deals 4 damage to target artifact creature."
//! - "{1}, {T}, Sacrifice Gremlin Mine: Remove up to four charge counters from target noncreature artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GremlinMine.GremlinMineEffect", apply)];

/// Prompts for how many charge counters to remove from target noncreature artifact and removes them.
/// Matches XMage GremlinMine.java line 88 verbatim (choices run 0..=existingCount without capping at 4).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let existing = game.obj(target).counter("charge");
    if existing <= 0 {
        return Some(());
    }
    let choices: Vec<String> = (0..=existing).map(|i| i.to_string()).collect();
    let q = Query::Choice {
        message: "Select number of charge counters to remove:".into(),
        choices: choices.clone(),
    };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let amount: i32 = chosen.parse().unwrap_or(0);
    if amount > 0 {
        if let Some((_, count)) = game.obj_mut(target).counters.iter_mut().find(|(k, _)| k == "charge") {
            *count -= amount;
        }
        game.obj_mut(target).counters.retain(|(_, n)| *n > 0);
    }
    Some(())
}
