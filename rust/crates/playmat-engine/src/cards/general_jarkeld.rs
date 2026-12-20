//! General Jarkeld: "{T}: Switch the blocking creatures of two target attacking creatures. Activate only during the
//! declare blockers step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GeneralJarkeld.GeneralJarkeldSwitchBlockersEffect", apply)];

/// Switches the blocking creatures between the two targeted attacking creatures without firing blocker triggers.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let objs = cx.objs(0);
    if objs.len() < 2 {
        return Some(());
    }
    let a1 = objs[0];
    let a2 = objs[1];
    if a1 == a2 {
        return Some(());
    }
    let in_combat = |g: &Game, a: ObjId| g.combat_groups.iter().any(|cg| cg.attacker == a && cg.left.is_none());
    if !in_combat(game, a1) || !in_combat(game, a2) {
        return Some(());
    }

    let mut blockers1: Vec<ObjId> = Vec::new();
    let mut blockers2: Vec<ObjId> = Vec::new();
    let mut multi_blockers: Vec<ObjId> = Vec::new();

    for b in game.obj(a1).blocked_by.clone() {
        if game.obj(b).zone != Zone::Battlefield {
            continue;
        }
        let count = game.obj(b).blocking.len();
        if count > 1 {
            if !multi_blockers.contains(&b) {
                multi_blockers.push(b);
            }
        } else if count == 1 && !blockers1.contains(&b) {
            blockers1.push(b);
        }
    }

    for b in game.obj(a2).blocked_by.clone() {
        if game.obj(b).zone != Zone::Battlefield {
            continue;
        }
        let count = game.obj(b).blocking.len();
        if count > 1 {
            if !multi_blockers.contains(&b) {
                multi_blockers.push(b);
            }
        } else if count == 1 && !blockers2.contains(&b) {
            blockers2.push(b);
        }
    }

    handle_single_blockers(game, &blockers1, a1, a2);
    handle_single_blockers(game, &blockers2, a2, a1);
    handle_multi_blockers(game, &multi_blockers, a1, a2);

    // Losing all blockers does not unblock an attacker, while gaining a blocker marks it blocked.
    if !game.obj(a1).blocked_by.is_empty() {
        game.obj_mut(a1).blocked = true;
    }
    if !game.obj(a2).blocked_by.is_empty() {
        game.obj_mut(a2).blocked = true;
    }
    Some(())
}

/// Moves creatures blocking only `from` to block `to` instead.
fn handle_single_blockers(game: &mut Game, blockers: &[ObjId], from: ObjId, to: ObjId) {
    for &b in blockers {
        game.obj_mut(from).blocked_by.retain(|x| *x != b);
        {
            let bo = game.obj_mut(b);
            bo.blocking.clear();
            bo.blocking.push(to);
            bo.blocks = 1;
        }
        if !game.obj(to).blocked_by.contains(&b) {
            game.obj_mut(to).blocked_by.push(b);
        }
    }
}

/// For creatures blocking multiple attackers, swaps `a1` and `a2` unless the creature is blocking both.
fn handle_multi_blockers(game: &mut Game, blockers: &[ObjId], a1: ObjId, a2: ObjId) {
    for &b in blockers {
        let in1 = game.obj(b).blocking.contains(&a1);
        let in2 = game.obj(b).blocking.contains(&a2);
        if in1 == in2 {
            continue;
        }
        let (from, to) = if in1 { (a1, a2) } else { (a2, a1) };
        game.obj_mut(from).blocked_by.retain(|x| *x != b);
        {
            let bo = game.obj_mut(b);
            bo.blocking.retain(|x| *x != from);
            if !bo.blocking.contains(&to) {
                bo.blocking.push(to);
            }
        }
        if !game.obj(to).blocked_by.contains(&b) {
            game.obj_mut(to).blocked_by.push(b);
        }
    }
}
