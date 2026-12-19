//! Mirrorwing Dragon: "Whenever a player casts an instant or sorcery spell that targets only Mirrorwing Dragon,
//! that player copies that spell for each other creature they control that the spell could target. Each copy targets
//! a different one of those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MirrorwingDragon.MirrorwingDragonCopyTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new MirrorwingDragonCopySpellEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        targets_only_me,
    ),
    Handler::effect("MirrorwingDragon.MirrorwingDragonCopySpellEffect", copy_for_each),
];

/// Checks `MirrorwingDragonCopyTriggeredAbility.checkSpell`: the triggering instant or sorcery spell has at least one
/// chosen target, and every chosen target is this Mirrorwing Dragon. Returns true on resolve (no intervening-if).
fn targets_only_me(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell.or_else(|| match item.targets.first().and_then(|ts| ts.first()) {
        Some(Target::Obj(o)) => Some(*o),
        _ => None,
    }) else {
        return false;
    };
    let me = item.card;
    let Some(spell_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let mut any_target = false;
    for t in spell_item.targets.iter().flatten() {
        any_target = true;
        if *t != Target::Obj(me) {
            return false;
        }
    }
    any_target
}

/// Copies the triggering spell for each other creature its controller controls that the spell could target, pointing
/// each copy at a different one of those creatures.
fn copy_for_each(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.item.cast_spell.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let Some(original) =
        game.stack.iter().rev().find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let spell_ctrl = original.controller;
    let me_on_bf = cx.source_on_battlefield(game).then_some(cx.source_id());
    let defs = spell_target_defs(&game.obj(original.card).def, &original);
    let active_defs: Vec<&TargetDef> = defs
        .iter()
        .enumerate()
        .filter(|(k, _)| original.targets.get(*k).is_some_and(|ts| !ts.is_empty()))
        .map(|(_, td)| td)
        .collect();
    if active_defs.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            Some(c) != me_on_bf
                && game.obj(c).controller == spell_ctrl
                && game.has_type(c, CardType::Creature)
                && active_defs.iter().all(|td| possible_targets(game, spell_ctrl, td, Some(original.card)).1.contains(&c))
        })
        .collect();
    for creature in creatures {
        let copy_id = copy_spell_with(game, d, &original, spell_ctrl, false, false)?;
        let zcc = game.obj(creature).zcc;
        if let Some(copy_item) = Arc::make_mut(&mut game.stack).iter_mut().rev().find(|i| i.card == copy_id) {
            for (k, group) in copy_item.targets.iter_mut().enumerate() {
                for (n, target) in group.iter_mut().enumerate() {
                    *target = Target::Obj(creature);
                    if let Some(zg) = copy_item.target_zcc.get_mut(k) {
                        if let Some(z) = zg.get_mut(n) {
                            *z = zcc;
                        }
                    }
                }
            }
        }
    }
    Some(())
}
