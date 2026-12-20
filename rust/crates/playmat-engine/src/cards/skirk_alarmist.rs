//! Skirk Alarmist: "Haste. {T}: Turn target face-down creature you control face up. At the beginning of the next end
//! step, sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkirkAlarmist.SkirkAlarmistEffect", apply)];

/// Registers a delayed trigger to sacrifice the targeted permanent at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let perm_zcc = game.obj(perm).zcc;
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, sacrifice this".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::SacrificeTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(perm, perm_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
