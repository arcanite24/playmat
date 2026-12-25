//! Feather, Radiant Arbiter: "Flying, lifelink. Whenever you cast a noncreature spell that targets only Feather,
//! you may choose any number of other creatures that spell could target and pay {2} for each of those creatures. If
//! you do, for each of those creatures, copy that spell. The copy targets that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FeatherRadiantArbiter.FeatherRadiantArbiterTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new FeatherRadiantArbiterEffect(), StaticFilters.FILTER_SPELL_NON_CREATURE, false, SetTargetPointer.SPELL)",
        targets_only_feather,
    ),
    Handler::effect("FeatherRadiantArbiter.FeatherRadiantArbiterEffect", apply),
];

fn targets_only_feather(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Obj(spell_id)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let Some(spell) = game.stack.iter().find(|i| i.card == spell_id && i.ability.is_none()) else {
        return false;
    };
    let mut has_target = false;
    for group in &spell.targets {
        for t in group {
            has_target = true;
            if *t != Target::Obj(item.card) {
                return false;
            }
        }
    }
    has_target
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(spell_id) = cx.obj(0) else {
        return Some(());
    };
    let Some(original) = game.stack.iter().find(|i| i.card == spell_id && i.ability.is_none()).cloned() else {
        return Some(());
    };
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.has_type(id, CardType::Creature))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        0,
        candidates.len(),
        "other creatures to copy the spell for ({2} each)",
    )?;
    if chosen.is_empty() {
        return Some(());
    }
    let total_cost = 2u32 * chosen.len() as u32;
    let cost = ManaCost { generic: total_cost, ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        return Some(());
    }
    for creature in chosen {
        let mut copy = original.clone();
        copy.targets = vec![vec![Target::Obj(creature)]];
        copy.target_zcc = vec![vec![game.obj(creature).zcc]];
        copy.controller = you;
        Arc::make_mut(&mut game.stack).push(copy);
    }
    Some(())
}
