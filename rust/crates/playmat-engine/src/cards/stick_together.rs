//! Stick Together: "Each player chooses a party from among creatures they control, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StickTogether.StickTogetherEffect", apply)];

const PARTY_ROLES: &[&str] = &["Cleric", "Rogue", "Warrior", "Wizard"];

/// Returns whether each creature in `cards` can be assigned a distinct party role.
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

/// Each player chooses up to four creatures they control forming a valid party, then every other creature is
/// sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_keep: Vec<ObjId> = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let party_pool: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == p && PARTY_ROLES.iter().any(|r| game.has_subtype(o, r))
            })
            .collect();
        let mut chosen: Vec<ObjId> = Vec::new();
        loop {
            if chosen.len() >= 4 {
                break;
            }
            let left: Vec<ObjId> = party_pool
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
            let answer = ask(game, d, p, &Query::Cards { objs: left.clone(), required: false });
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
        to_keep.extend(chosen);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && !to_keep.contains(&o))
        .collect();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            sacrifice(game, c);
        }
    }
    Some(())
}
