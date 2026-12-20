//! Sorrow's Path: "{T}: Choose two target blocking creatures an opponent controls. If each of those creatures could block
//! all creatures that the other is blocking, remove both of them from combat. Each one then blocks all creatures the
//! other was blocking. Whenever Sorrow's Path becomes tapped, it deals 2 damage to you and each creature you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SorrowsPath.SorrowsPathSwitchBlockersEffect", switch_blockers)];

/// Checks whether `blocker` could legally block every creature in `attackers`.
fn can_block_all(game: &Game, blocker: ObjId, attackers: &[ObjId]) -> bool {
    if attackers.is_empty() {
        return true;
    }
    if game.obj(blocker).tapped {
        return false;
    }
    let max = max_blocks(game, blocker);
    if max != 0 && attackers.len() > max as usize {
        return false;
    }
    attackers.iter().all(|&a| can_block(game, blocker, a))
}

/// Assigns `blocker` to block every creature in `attackers`.
fn assign_blocker(game: &mut Game, blocker: ObjId, attackers: &[ObjId]) {
    for &attacker in attackers {
        game.obj_mut(blocker).blocking.push(attacker);
        game.obj_mut(blocker).blocks += 1;
        let by = &mut game.obj_mut(attacker).blocked_by;
        by.retain(|&x| x != blocker);
        by.push(blocker);
        game.obj_mut(attacker).blocked = true;
    }
}

/// Switches the creatures blocked by two target blocking creatures if each can block all attackers the other blocks.
fn switch_blockers(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let objs = cx.objs(0);
    if objs.len() < 2 {
        return Some(());
    }
    let (blocker1, blocker2) = (objs[0], objs[1]);
    if game.obj(blocker1).zone != Zone::Battlefield || game.obj(blocker2).zone != Zone::Battlefield {
        return Some(());
    }
    let attackers1: Vec<ObjId> = game
        .obj(blocker1)
        .blocking
        .iter()
        .copied()
        .filter(|&a| game.obj(a).zone == Zone::Battlefield && game.obj(a).attacking.is_some())
        .collect();
    let attackers2: Vec<ObjId> = game
        .obj(blocker2)
        .blocking
        .iter()
        .copied()
        .filter(|&a| game.obj(a).zone == Zone::Battlefield && game.obj(a).attacking.is_some())
        .collect();
    if !can_block_all(game, blocker1, &attackers2) || !can_block_all(game, blocker2, &attackers1) {
        return Some(());
    }
    remove_from_combat(game, blocker1);
    remove_from_combat(game, blocker2);
    assign_blocker(game, blocker1, &attackers2);
    assign_blocker(game, blocker2, &attackers1);
    Some(())
}
