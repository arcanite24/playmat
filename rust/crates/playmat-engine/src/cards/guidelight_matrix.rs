//! `SaddleTargetMountEffect` (Guidelight Matrix): "Target Mount you control becomes saddled until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaddleTargetMountEffect", apply)];

/// Marks the targeted permanent saddled for this turn if it is on the battlefield and has a saddle ability
/// (`SaddleAbility.applySaddle`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(mount) = cx.obj(0) else { return Some(()) };
    let o = game.obj(mount);
    if o.zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = o.zcc;
    let is_saddle = |a: &AbilityDef| match a {
        AbilityDef::ActivateAsSorceryActivatedAbility { effects, cost, .. }
        | AbilityDef::SimpleActivatedAbility { effects, cost, .. } => {
            effects.iter().any(|e| matches!(e, EffectDef::SaddleEventEffect))
                || cost.iter().any(|c| matches!(c, CostDef::SaddleCost { .. }))
        }
        _ => false,
    };
    let has_saddle = o.def.abilities.iter().any(is_saddle)
        || game
            .grants
            .iter()
            .filter(|g| g.target == mount && g.zcc == zcc)
            .any(|g| is_saddle(&g.ability));
    if has_saddle {
        let mark = format!("saddled{}", game.turn);
        let ob = game.obj_mut(mount);
        if !ob.marks.contains(&mark) {
            ob.marks.push(mark);
        }
    }
    Some(())
}
