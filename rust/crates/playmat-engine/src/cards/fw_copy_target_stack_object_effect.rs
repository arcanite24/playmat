//! `CopyTargetStackObjectEffect(useController, useLKI, chooseTargets[, amount, applier])`: copy the targeted spell or
//! ability on the stack one or more times (Increasing Vengeance, Venser, Fervent Forger, Complete the Circuit, Bonus
//! Round, and nonlegendary RemoveTypeCopyApplier variants).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CopyTargetStackObjectEffect", apply).args(&[
        "bool",
        "bool",
        "bool",
        "int",
        "one_of:null|new RemoveTypeCopyApplier(SuperType.LEGENDARY)",
    ]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let use_controller = cx.args.first().is_some_and(|s| s == "true");
    let choose_targets = cx.args.get(2).is_none_or(|s| s == "true");
    let amount = cx.arg_int(3).unwrap_or(1).max(0) as usize;
    let not_legendary = cx
        .args
        .get(4)
        .is_some_and(|s| s == "new RemoveTypeCopyApplier(SuperType.LEGENDARY)");

    let (original, resolving) = match game.stack.iter().rposition(|i| i.card == target) {
        Some(at) => (game.stack[at].clone(), false),
        None => match game.resolving_item.clone().filter(|i| i.card == target) {
            Some(i) => (i, true),
            None => return Some(()),
        },
    };
    let copy_controller = if use_controller { original.controller } else { cx.controller() };

    if original.ability.is_none() && original.delayed.is_none() {
        for _ in 0..amount {
            copy_spell_with(game, d, &original, copy_controller, choose_targets, not_legendary)?;
        }
        return Some(());
    }

    if let Some((i, _)) = original.ability {
        if matches!(
            game.item_def(&original).abilities.get(i),
            Some(AbilityDef::SimpleActivatedAbility { cant_be_copied: true, .. })
        ) {
            return Some(());
        }
    }
    for _ in 0..amount {
        let mut copy = original.clone();
        copy.controller = copy_controller;
        copy.ward_of = None;
        if resolving {
            for (ts, zs) in copy.targets.iter().zip(copy.target_zcc.iter_mut()) {
                for (t, z) in ts.iter().zip(zs.iter_mut()) {
                    if *t == Target::Obj(original.card) {
                        *z = u32::MAX;
                    }
                }
            }
        }
        Arc::make_mut(&mut game.stack).push(copy);
        let top = game.stack.len() - 1;
        if choose_targets && !choose_new_targets(game, d, top, copy_controller, false) {
            return None;
        }
    }
    Some(())
}
