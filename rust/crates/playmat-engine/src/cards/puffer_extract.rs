//! Puffer Extract: "{X}, {T}: Target creature you control gets +X/+X until end of turn. Destroy it at the beginning
//! of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PufferExtract.PufferExtractEffect", apply)];

/// Gives the targeted creature +X/+X until end of turn and schedules destroying it at the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let x = cx.item.x;
    boost(game, target, x, x, Duration::EndOfTurn);
    let target_zcc = game.obj(target).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, destroy that creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DestroyTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(target, target_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
