//! Depthshaker Titan: "When this creature enters, any number of target noncreature artifacts you control become 3/3
//! artifact creatures. Sacrifice them at the beginning of the next end step. Each artifact creature you control has
//! melee, trample, and haste."

use super::*;
use crate::state::Delayed;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[Handler::effect("DepthshakerTitan.DepthshakerTitanEffect", apply)];

/// Schedules a delayed trigger to sacrifice the targeted artifacts at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let sacrifice: Vec<(ObjId, u32)> = cx
        .objs(0)
        .into_iter()
        .filter(|&id| game.obj(id).zone == Zone::Battlefield)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if sacrifice.is_empty() {
        return Some(());
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice those artifacts.".into(),
        sacrifice,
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
