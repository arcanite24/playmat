//! Chef's Kiss: "Gain control of target spell that targets only a single permanent or player. Copy it, then
//! reselect the targets at random for the spell and the copy. The new targets can't be you or a permanent you
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChefsKiss.ChefsKissEffect", apply),
    Handler::predicate("ChefsKiss.ChefsKissPredicate", only_single_perm_or_player),
];

/// Returns the distinct permanent or player targets of a stack item.
fn perm_or_player_targets(game: &Game, item: &StackItem) -> Vec<(usize, usize, Target)> {
    let mut found = Vec::new();
    let mut distinct = Vec::new();
    for (g, group) in item.targets.iter().enumerate() {
        for (i, &t) in group.iter().enumerate() {
            let valid = match t {
                Target::Player(_) => true,
                Target::Obj(o) => game.obj(o).zone == Zone::Battlefield,
            };
            if valid {
                if !distinct.contains(&t) {
                    distinct.push(t);
                }
                found.push((g, i, t));
            }
        }
    }
    if distinct.len() == 1 { found } else { Vec::new() }
}

/// Predicate matching spells that target only a single permanent or player.
fn only_single_perm_or_player(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) else {
        return false;
    };
    !perm_or_player_targets(game, item).is_empty()
}

/// Returns the zone change count stored for a target (`0` for players).
fn zcc_of(game: &Game, t: Target) -> u32 {
    match t {
        Target::Obj(o) => game.obj(o).zcc,
        Target::Player(_) => 0,
    }
}

/// Gains control of the targeted spell, copies it, and reselects random legal targets for both.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell_id) = cx.obj(0) else {
        return Some(());
    };
    let Some(idx) = game.stack.iter().position(|i| i.card == spell_id && i.ability.is_none()) else {
        return Some(());
    };
    let orig = {
        let stack = Arc::make_mut(&mut game.stack);
        stack[idx].controller = you;
        stack[idx].clone()
    };
    game.obj_mut(spell_id).controller = you;

    let slots = perm_or_player_targets(game, &orig);
    let def = orig.def.clone().unwrap_or_else(|| game.obj(spell_id).def.clone());
    let tdefs = spell_target_defs(&def, &orig);

    let mut possible = Vec::new();
    if let Some(&(g, _, _)) = slots.first() {
        if let Some(tdef) = tdefs.get(g) {
            let (cand_players, cand_objs) = possible_targets(game, you, tdef, Some(spell_id));
            for s in 0..game.seats() {
                if s != you && !game.player(s).lost && cand_players.contains(&s) {
                    possible.push(Target::Player(s));
                }
            }
            for p in game.battlefield.iter().copied() {
                if game.obj(p).controller != you && cand_objs.contains(&p) {
                    possible.push(Target::Obj(p));
                }
            }
        }
    }

    let (copy_target, orig_target) = if possible.is_empty() {
        (None, None)
    } else {
        let ci = game.rng.next_int_bound(possible.len() as i32) as usize;
        let oi = game.rng.next_int_bound(possible.len() as i32) as usize;
        (Some(possible[ci]), Some(possible[oi]))
    };

    let copy_id = copy_spell_with(game, d, &orig, you, false, false)?;
    if let Some(new_t) = copy_target {
        let z = zcc_of(game, new_t);
        if let Some(copy_item) =
            Arc::make_mut(&mut game.stack).iter_mut().rev().find(|i| i.card == copy_id)
        {
            for &(g, i, _) in &slots {
                if let Some(slot) = copy_item.targets.get_mut(g).and_then(|v| v.get_mut(i)) {
                    *slot = new_t;
                }
                if let Some(slot) = copy_item.target_zcc.get_mut(g).and_then(|v| v.get_mut(i)) {
                    *slot = z;
                }
            }
        }
    }
    if let Some(new_t) = orig_target {
        let z = zcc_of(game, new_t);
        if let Some(orig_item) = Arc::make_mut(&mut game.stack)
            .iter_mut()
            .find(|i| i.card == spell_id && i.ability.is_none())
        {
            for &(g, i, _) in &slots {
                if let Some(slot) = orig_item.targets.get_mut(g).and_then(|v| v.get_mut(i)) {
                    *slot = new_t;
                }
                if let Some(slot) = orig_item.target_zcc.get_mut(g).and_then(|v| v.get_mut(i)) {
                    *slot = z;
                }
            }
        }
    }
    Some(())
}
