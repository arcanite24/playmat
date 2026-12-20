//! Forgotten Ancient: "Whenever a player casts a spell, you may put a +1/+1 counter on Forgotten Ancient. At the
//! beginning of your upkeep, you may move any number of +1/+1 counters from Forgotten Ancient onto other creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForgottenAncient.ForgottenAncientEffect", apply)];

/// Loops choosing another creature and how many remaining +1/+1 counters to move onto it, then moves all queued
/// counters together.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let mut remaining = game.obj(src).counter("+1/+1");
    if remaining <= 0 {
        return Some(());
    }
    let mut movements: Vec<(ObjId, i32)> = Vec::new();
    loop {
        let others: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| *o != src && game.has_type(*o, CardType::Creature))
            .collect();
        if others.is_empty() {
            break;
        }
        let chosen = choose_cards_with(game, d, you, &others, &others, 1, 1, "move +1/+1 counters onto", true)?;
        let Some(&target) = chosen.first() else { break };
        let amount = loop {
            match ask(game, d, you, &Query::Amount { min: 0, max: remaining }) {
                Answer::Int(n) if (0..=remaining).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if amount == 0 {
            break;
        }
        if let Some((_, count)) = movements.iter_mut().find(|(id, _)| *id == target) {
            *count += amount;
        } else {
            movements.push((target, amount));
        }
        remaining -= amount;
        if remaining <= 0 || !choose_use(game, d, you, "Move additional counters?")? {
            break;
        }
    }
    for (target, count) in movements {
        let o = game.obj_mut(src);
        o.add_counters("+1/+1", -count);
        o.counters.retain(|(_, k)| *k > 0);
        if game.obj(target).zone == Zone::Battlefield {
            add_counters_by(game, target, "+1/+1", count, Some(you));
        }
    }
    Some(())
}
