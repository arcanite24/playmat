//! Range Trooper: "Trooper creatures you control have 'When this creature enters the battlefield, you may exile
//! target creature. Return that creature to the battlefield at the beginning of the next end step.'"

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("RangeTrooper.RangeTrooperEffect", apply)];

/// Exiles the targeted creature and queues a delayed trigger to return it under its owner's control at the next end
/// step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile {
        return Some(());
    }
    let tzcc = game.obj(target).zcc;
    game.obj_mut(target).exiled_with = Some((src, zcc));
    game.exiled_for_source.push((src, zcc, target));
    let delayed = Delayed {
        rule: "At the beginning of the next end step, Return that card to the battlefield under its owner's control at the beginning of the next end step."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
            your_control: false,
            tapped: false,
            counters: None,
        }],
        source_zcc: zcc,
        fixed: vec![(target, tzcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
