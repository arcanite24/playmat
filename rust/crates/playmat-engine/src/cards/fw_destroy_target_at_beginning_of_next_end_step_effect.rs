//! `DestroyTargetAtBeginningOfNextEndStepEffect()`:
//! "Destroy that creature at the beginning of the next end step" (Mogg Cannon, Stone Giant, Blood Frenzy).

use super::*;
use crate::state::Delayed;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[Handler::effect("DestroyTargetAtBeginningOfNextEndStepEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let zcc = game.obj(target).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, destroy that creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DestroyTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(target, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), cx.controller())
    });
    Some(())
}
