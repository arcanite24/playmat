//! Lowland Oaf: "{T}: Target Goblin creature you control gets +1/+0 and gains flying until end of turn. Sacrifice
//! that creature at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LowlandOaf.LowlandOafEffect", apply)];

/// Creates a delayed triggered ability to sacrifice the targeted creature at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice this".into(),
        sacrifice: vec![(target, zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
