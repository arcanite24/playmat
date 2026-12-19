//! Eivor, Wolf-Kissed: "Whenever Eivor, Wolf-Kissed deals combat damage to a player, you mill that many cards. You
//! may put a Saga card and/or a land card from among them onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EivorWolfKissed.EivorWolfKissedEffect", apply)];

/// checks whether the chosen cards can be assigned to distinct (Saga, Land) slots
fn fits_saga_and_land(game: &Game, cards: &[ObjId]) -> bool {
    let is_saga = |id: ObjId| game.has_subtype(id, "Saga");
    let is_land = |id: ObjId| game.has_type(id, CardType::Land);
    match cards {
        [] => true,
        &[a] => is_saga(a) || is_land(a),
        &[a, b] => (is_saga(a) && is_land(b)) || (is_land(a) && is_saga(b)),
        _ => false,
    }
}

/// mills cards equal to combat damage dealt, then lets the controller put a Saga and/or a land from among them in play
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(damage as usize).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let candidates: Vec<ObjId> = top
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard && (game.has_subtype(c, "Saga") || game.has_type(c, CardType::Land)))
        .collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut asked = false;
    loop {
        let left: Vec<ObjId> = candidates
            .iter()
            .copied()
            .filter(|&c| {
                if chosen.contains(&c) {
                    return false;
                }
                let mut trial = chosen.clone();
                trial.push(c);
                fits_saga_and_land(game, &trial)
            })
            .collect();
        if asked && (chosen.len() >= 2 || left.is_empty()) {
            break;
        }
        asked = true;
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|&c| c != o),
            Answer::Obj(o) if left.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
