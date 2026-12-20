//! Grime Gorger: "Menace. Whenever Grime Gorger attacks, exile up to one card of each card type from defending
//! player's graveyard. Put a +1/+1 counter on Grime Gorger for each card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrimeGorger.GrimeGorgerEffect", apply)];

/// Returns whether each card in `types` can be assigned a distinct `CardType` from its own types.
fn can_assign_distinct(types: &[Vec<CardType>], idx: usize, used: &mut Vec<CardType>) -> bool {
    if idx == types.len() {
        return true;
    }
    for &t in &types[idx] {
        if !used.contains(&t) {
            used.push(t);
            if can_assign_distinct(types, idx + 1, used) {
                return true;
            }
            used.pop();
        }
    }
    false
}

/// Lets the controller choose up to one card of each card type from the defending player's graveyard (matching
/// XMage's GrimeGorgerTarget role assignment check), exiles them, and adds that many +1/+1 counters to Grime Gorger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defender) = cx.player(0) else { return Some(()) };
    let graveyard: Vec<ObjId> = game.player(defender).graveyard.clone();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut chosen_types: Vec<Vec<CardType>> = Vec::new();
    loop {
        let possible: Vec<ObjId> = graveyard
            .iter()
            .copied()
            .filter(|&c| {
                if chosen.contains(&c) {
                    return false;
                }
                let mut candidate_types = chosen_types.clone();
                candidate_types.push(game.obj(c).def.types.clone());
                let mut used = Vec::new();
                can_assign_distinct(&candidate_types, 0, &mut used)
            })
            .collect();
        if possible.is_empty() && !chosen.is_empty() {
            break;
        }
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => {
                if let Some(pos) = chosen.iter().position(|&x| x == o) {
                    chosen.remove(pos);
                    chosen_types.remove(pos);
                }
            }
            Answer::Obj(o) if possible.contains(&o) => {
                chosen.push(o);
                chosen_types.push(game.obj(o).def.types.clone());
            }
            Answer::Bool(_) => break,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    if chosen.is_empty() {
        return Some(());
    }
    for &c in &chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    let exiled_count = chosen.iter().filter(|&&c| game.obj(c).zone == Zone::Exile).count() as i32;
    if exiled_count > 0 && cx.source_on_battlefield(game) {
        put_counters(game, cx.source_id(), "+1/+1", exiled_count, you);
    }
    Some(())
}
