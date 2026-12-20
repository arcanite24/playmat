//! Lifeline: "Whenever a creature dies, if another creature is on the battlefield, return the first card to the
//! battlefield under its owner's control at the beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("Lifeline.LifelineEffect", apply)];

/// Schedules a delayed trigger at the beginning of the next end step to return the died creature card to the
/// battlefield under its owner's control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    if game.obj(died).zone != Zone::Graveyard || game.obj(died).token {
        return Some(());
    }
    let zcc = game.obj(died).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that card to the battlefield under it's owner's control \
               at the beginning of the next end step."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect { your_control: false, tapped: false, counters: None }],
        source_zcc: cx.source.1,
        fixed: vec![(died, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
