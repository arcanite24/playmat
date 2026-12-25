//! Verrak, Warped Sengir: "Whenever you activate an ability that isn't a mana ability, if life was paid to activate
//! it, you may pay that much life again. If you do, copy that ability. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VerrakWarpedSengir.VerrakWarpedSengirTriggeredAbility",
        "new ActivateAbilityTriggeredAbility(new VerrakWarpedSengirEffect(), StaticFilters.FILTER_SPELL_OR_ABILITY, SetTargetPointer.SPELL)",
        activated_with_life_paid,
    ),
    Handler::effect("VerrakWarpedSengir.VerrakWarpedSengirEffect", apply),
];

fn life_paid_for(game: &Game, item: &StackItem) -> i32 {
    let Some((idx, _)) = item.ability else {
        return 0;
    };
    let def = item.def.as_deref().unwrap_or(&game.obj(item.card).def);
    let Some(ab) = def.abilities.get(idx) else {
        return 0;
    };
    let Some((_, _, _, cs, _)) = ab.activated() else {
        return 0;
    };
    cs.iter()
        .filter_map(|c| {
            if let CostDef::PayLifeCost { amount } = c {
                Some(*amount)
            } else {
                None
            }
        })
        .sum()
}

fn activated_with_life_paid(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(target_obj)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let Some(stack_item) = game.stack.iter().rev().find(|s| s.card == target_obj && s.ability.is_some()) else {
        return false;
    };
    stack_item.controller == item.controller && life_paid_for(game, stack_item) > 0
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_obj) = cx.obj(0) else {
        return Some(());
    };
    let Some(stack_item) = game
        .stack
        .iter()
        .rev()
        .find(|s| s.card == target_obj && s.ability.is_some())
        .cloned()
    else {
        return Some(());
    };
    let life_paid = life_paid_for(game, &stack_item);
    if life_paid <= 0 || game.player(you).life < life_paid {
        return Some(());
    }
    if !choose_use(game, d, you, &format!("Pay {life_paid} life to copy that ability?"))? {
        return Some(());
    }
    lose_life(game, you, life_paid);
    copy_spell(game, d, &stack_item, you);
    (!d.stopped()).then_some(())
}
