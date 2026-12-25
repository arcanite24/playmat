//! Imprison: "Whenever a player activates an ability of enchanted creature with {T} in its activation cost that isn't
//! a mana ability, you may pay {1}. If you do, counter that ability. If you don't, destroy Imprison."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Imprison.ImprisonTriggeredAbility",
        "new ActivateAbilityTriggeredAbility(new DoIfCostPaid(new CounterTargetEffect(), new DestroySourceEffect(), new ManaCostsImpl<>(\"{1}\")), StaticFilters.FILTER_SPELL_OR_ABILITY, SetTargetPointer.SPELL)",
        enchanted_tap_ability,
    ),
    Handler::effect("Imprison.ImprisonUnblockEffect", unblock_effect),
];

fn enchanted_tap_ability(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(attached) = game.attached(item.card) else {
        return false;
    };
    let Some(Target::Obj(target_obj)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let Some(stack_item) = game.stack.iter().find(|s| s.card == target_obj && s.ability.is_some()) else {
        return false;
    };
    if stack_item.card != attached {
        return false;
    }
    let Some((idx, _)) = stack_item.ability else {
        return false;
    };
    let def = stack_item.def.as_deref().unwrap_or(&game.obj(attached).def);
    let Some(ab) = def.abilities.get(idx) else {
        return false;
    };
    ab.activated()
        .is_some_and(|(_, _, _, cs, _)| cs.iter().any(|c| matches!(c, CostDef::TapSourceCost)))
}

fn unblock_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = game.attached(cx.source_id()) else {
        return Some(());
    };
    if !game.has_type(creature, CardType::Creature) {
        return Some(());
    }
    let mut blocked_attackers: Vec<ObjId> = Vec::new();
    for &id in game.battlefield.iter() {
        if game.obj(id).blocked_by.contains(&creature) {
            blocked_attackers.push(id);
        }
    }
    for att in blocked_attackers {
        let ao = game.obj_mut(att);
        ao.blocked_by.retain(|&b| b != creature);
        if ao.blocked_by.is_empty() {
            ao.blocked = false;
        }
    }
    let o = game.obj_mut(creature);
    o.tapped = true;
    o.attacking = None;
    o.attacking_pw = None;
    o.blocking.clear();
    o.blocked_by.clear();
    Some(())
}
