//! Radiate: "Choose target instant or sorcery spell that targets only a single permanent or player. Copy that spell for
//! each other permanent or player the spell could target. Each copy targets a different one of those permanents and
//! players."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("Radiate.SpellWithOnlySingleTargetPredicate", single_target),
    Handler::predicate("Radiate.SpellWithOnlyPermanentOrPlayerTargetsPredicate", permanent_or_player_targets),
    Handler::effect("Radiate.RadiateEffect", apply),
];

fn stack_item_for(game: &Game, id: ObjId) -> Option<&StackItem> {
    game.stack.iter().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
}

fn single_target(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = stack_item_for(game, id) else { return false };
    let mut single: Option<Target> = None;
    for &t in item.targets.iter().flatten() {
        match single {
            None => single = Some(t),
            Some(prev) if prev == t => {}
            Some(_) => return false,
        }
    }
    single.is_some()
}

fn permanent_or_player_targets(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = stack_item_for(game, id) else { return false };
    let mut any = false;
    for &t in item.targets.iter().flatten() {
        any = true;
        match t {
            Target::Player(_) => {}
            Target::Obj(o) if game.obj(o).zone == Zone::Battlefield && !game.obj(o).phased_out => {}
            Target::Obj(_) => return false,
        }
    }
    any
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell_id) = cx.obj(0) else { return Some(()) };
    let Some(original) = stack_item_for(game, spell_id).cloned() else { return Some(()) };
    let Some(&ignore_target) = original.targets.iter().flatten().next() else { return Some(()) };
    let def = game.obj(spell_id).def.clone();
    let target_defs = spell_target_defs(&def, &original);
    let Some(tdef) = target_defs.first() else { return Some(()) };
    let (players, perms) = possible_targets_all(game, original.controller, tdef, Some(spell_id));
    let mut candidates: Vec<Target> = Vec::new();
    for p in perms {
        let t = Target::Obj(p);
        if t != ignore_target && !candidates.contains(&t) {
            candidates.push(t);
        }
    }
    for p in players {
        let t = Target::Player(p);
        if t != ignore_target && !candidates.contains(&t) {
            candidates.push(t);
        }
    }
    for t in candidates {
        let Some(_copy_id) = copy_spell_with(game, d, &original, you, false, false) else {
            if d.stopped() {
                return None;
            }
            continue;
        };
        let zcc = match t {
            Target::Obj(o) => game.obj(o).zcc,
            Target::Player(_) => 0,
        };
        if let Some(top) = Arc::make_mut(&mut game.stack).last_mut() {
            top.targets = vec![vec![t]];
            top.target_zcc = vec![vec![zcc]];
        }
    }
    Some(())
}
