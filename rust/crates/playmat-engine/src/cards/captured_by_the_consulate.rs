//! Captured by the Consulate: "Enchant creature you don't control. Enchanted creature can't attack. Whenever an
//! opponent casts a spell, if it has a single target, change the target to enchanted creature if able."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CapturedByTheConsulate.CapturedByTheConsulateTriggeredAbility",
        "new SpellCastOpponentTriggeredAbility($0, $1, StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        has_single_target,
    ),
    Handler::effect("CapturedByTheConsulate.CapturedByTheConsulateEffect", change_target),
];

/// `checkTrigger` + `checkInterveningIfClause`: the opponent's spell on the stack has exactly one target across all
/// selected modes.
fn has_single_target(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell_id)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let Some(spell) =
        game.stack.iter().rev().find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let total: usize = spell.targets.iter().map(|g| g.len()).sum();
    total == 1
}

/// Changes the spell's single target to the enchanted creature (using LKI if Captured by the Consulate left the
/// battlefield) if it is a legal target for that spell.
fn change_target(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_obj = game.obj(src);
    let enchanted = if src_obj.zone == Zone::Battlefield && src_obj.zcc == cx.source.1 {
        game.attached(src)
    } else if src_obj.zcc == cx.source.1 + 1 {
        src_obj.lki_attached_to.and_then(|(to, zcc)| {
            let o = game.obj(to);
            (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(to)
        })
    } else {
        None
    };
    let Some(enchanted) = enchanted else { return Some(()) };
    let Some(spell_id) = cx.obj(0) else { return Some(()) };
    let Some(at) =
        game.stack.iter().rposition(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
    else {
        return Some(());
    };
    let item = game.stack[at].clone();
    let total: usize = item.targets.iter().map(|g| g.len()).sum();
    if total != 1 {
        return Some(());
    }
    let Some(k) = item.targets.iter().position(|g| g.len() == 1) else {
        return Some(());
    };
    let new_target = Target::Obj(enchanted);
    if item.targets[k][0] == new_target {
        return Some(());
    }
    let defs = item_target_defs(game, &item);
    let Some(tdef) = defs.get(k) else { return Some(()) };
    let (_, legal_objs) = possible_targets(game, item.controller, tdef, Some(item.card));
    if !legal_objs.contains(&enchanted) {
        return Some(());
    }
    let new_zcc = game.obj(enchanted).zcc;
    if let Some(s) = Arc::make_mut(&mut game.stack).get_mut(at) {
        s.targets[k][0] = new_target;
        if let Some(z) = s.target_zcc.get_mut(k).and_then(|zs| zs.get_mut(0)) {
            *z = new_zcc;
        }
    }
    Some(())
}
