//! Alora, Merry Thief: "Whenever you attack, up to one target attacking creature can't be blocked this turn. Return
//! that creature to its owner's hand at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AloraMerryThief.AloraMerryThiefEffect", apply)];

/// Schedules a delayed trigger at the beginning of the next end step to return the targeted creature to its owner's
/// hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(creature).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that creature to its owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(creature, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
