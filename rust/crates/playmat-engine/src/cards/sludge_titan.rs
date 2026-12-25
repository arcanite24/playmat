//! Sludge Titan: "Whenever this creature enters or attacks, mill five cards. You may put a creature card and/or a
//! land card from among them into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SludgeTitan.SludgeTitanEffect", apply)];

fn is_public(zone: Zone) -> bool {
    matches!(zone, Zone::Graveyard | Zone::Exile | Zone::Battlefield | Zone::Stack | Zone::Command)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    let cards: Vec<ObjId> = top.into_iter().filter(|c| is_public(game.obj(*c).zone)).collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < 2 {
        let left: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|&c| {
                if chosen.contains(&c) {
                    return false;
                }
                let is_cr = game.has_type(c, CardType::Creature);
                let is_ln = game.has_type(c, CardType::Land);
                if chosen.is_empty() {
                    is_cr || is_ln
                } else {
                    let f = chosen[0];
                    let f_cr = game.has_type(f, CardType::Creature);
                    let f_ln = game.has_type(f, CardType::Land);
                    (f_cr && is_ln) || (f_ln && is_cr)
                }
            })
            .collect();
        let prev = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                if chosen.len() >= 2 {
                    break;
                }
                let f = chosen[0];
                let f_cr = game.has_type(f, CardType::Creature);
                let f_ln = game.has_type(f, CardType::Land);
                let any_left = cards.iter().any(|&c| {
                    !chosen.contains(&c)
                        && ((f_cr && game.has_type(c, CardType::Land))
                            || (f_ln && game.has_type(c, CardType::Creature)))
                });
                if !any_left {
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
        if is_public(game.obj(c).zone) {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
