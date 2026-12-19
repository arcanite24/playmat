//! Harper Recruiter: "Whenever Harper Recruiter attacks, look at the top four cards of your library. You may reveal a
//! Cleric card, a Rogue card, a Warrior card, and/or a Wizard card from among them and put those cards into your hand.
//! Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HarperRecruiter.HarperRecruiterEffect", apply)];

const PARTY_ROLES: &[&str] = &["Cleric", "Rogue", "Warrior", "Wizard"];

/// Returns whether each card can be assigned a distinct role from Cleric, Rogue, Warrior, or Wizard.
fn distinct_party_roles(game: &Game, cards: &[ObjId]) -> bool {
    let roles: Vec<Vec<usize>> = cards
        .iter()
        .map(|c| {
            PARTY_ROLES
                .iter()
                .enumerate()
                .filter_map(|(idx, r)| game.has_subtype(*c, r).then_some(idx))
                .collect()
        })
        .collect();
    fn find(i: usize, roles: &[Vec<usize>], owners: &mut Vec<(usize, usize)>, seen: &mut Vec<usize>) -> bool {
        for &r in &roles[i] {
            if seen.contains(&r) {
                continue;
            }
            seen.push(r);
            let owner = owners.iter().find(|(role, _)| *role == r).map(|(_, o)| *o);
            if match owner {
                None => true,
                Some(o) => find(o, roles, owners, seen),
            } {
                owners.retain(|(role, _)| *role != r);
                owners.push((r, i));
                return true;
            }
        }
        false
    }
    let mut owners = Vec::new();
    for i in 0..roles.len() {
        find(i, &roles, &mut owners, &mut Vec::new());
    }
    owners.len() >= cards.len()
}

/// Looks at the top four cards, lets you pick up to one Cleric, Rogue, Warrior, and Wizard, reveals and puts them into
/// hand, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game.player(controller).library.iter().take(4).copied().collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    if !cards.is_empty() {
        loop {
            if chosen.len() >= 4 {
                break;
            }
            let left: Vec<ObjId> = cards
                .iter()
                .copied()
                .filter(|c| {
                    if chosen.contains(c) {
                        return false;
                    }
                    let mut candidate = chosen.clone();
                    candidate.push(*c);
                    distinct_party_roles(game, &candidate)
                })
                .collect();
            if !chosen.is_empty() && left.is_empty() {
                break;
            }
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
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if !chosen.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown: Vec<(ObjId, Zone)> = chosen.iter().map(|c| (*c, game.obj(*c).zone)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: shown,
        });
        for c in &chosen {
            game.move_to(*c, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_on_library(game, d, controller, &rest, false, false) {
        return None;
    }
    Some(())
}
