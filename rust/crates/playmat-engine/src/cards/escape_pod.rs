//! Escape Pod: "Exile target creature you control. Return that card to the battlefield under your control at the
//! beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EscapePod.EscapePodEffect", apply)];

/// Exiles the targeted creature and schedules a delayed trigger to return it under your control at the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    let fixed = vec![(target, game.obj(target).zcc)];
    let delayed = Delayed {
        rule: "At the beginning of the next end step, Return that card to the battlefield under your control at the beginning of the next end step.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
            your_control: true,
            tapped: false,
            counters: None,
        }],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
