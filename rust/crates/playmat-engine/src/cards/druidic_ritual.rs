//! Druidic Ritual: "You may mill three cards. Then return up to one creature card and up to one land card from your
//! graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DruidicRitual.DruidicRitualEffect", apply)];

fn can_add(game: &Game, chosen: &[ObjId], cand: ObjId) -> bool {
    if chosen.contains(&cand) || chosen.len() >= 2 {
        return false;
    }
    if chosen.is_empty() {
        return game.has_type(cand, CardType::Creature) || game.has_type(cand, CardType::Land);
    }
    let a = chosen[0];
    let ac = game.has_type(a, CardType::Creature);
    let al = game.has_type(a, CardType::Land);
    let bc = game.has_type(cand, CardType::Creature);
    let bl = game.has_type(cand, CardType::Land);
    (ac && bl) || (al && bc)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if choose_use(game, d, controller, "Mill three cards?")? {
        let top: Vec<ObjId> = game.player(controller).library.iter().take(3).copied().collect();
        note(game, EventKind::Milled, Some(controller), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    let possible: Vec<ObjId> = game
        .player(controller)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature) || game.has_type(*c, CardType::Land))
        .collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < 2 {
        let left: Vec<ObjId> = possible.iter().copied().filter(|c| can_add(game, &chosen, *c)).collect();
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, controller, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                if possible.iter().all(|c| chosen.contains(c) || !can_add(game, &chosen, *c)) {
                    break;
                }
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
