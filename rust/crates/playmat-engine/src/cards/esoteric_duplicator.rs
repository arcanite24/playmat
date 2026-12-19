//! Esoteric Duplicator: "Whenever you sacrifice Esoteric Duplicator or another artifact, you may pay {2}. If you do,
//! at the beginning of the next end step, create a token that's a copy of that artifact."

use super::*;

const CREATE_COPY: &str = "EsotericDuplicator.CreateSavedTokenCopy";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EsotericDuplicator.EsotericDuplicatorEffect", apply),
    Handler::effect(CREATE_COPY, create_copy),
];

/// Schedules a delayed trigger at the beginning of the next end step to create a token copy of the sacrificed
/// permanent (`getValue("sacrificedPermanent")`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(sac) = cx.item.sacrificed_permanent else { return Some(()) };
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": CREATE_COPY})).ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, create a token that's a copy of it.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        sacrificed_permanent: Some(sac),
        ..StackItem::spell(cx.source_id(), cx.controller())
    });
    Some(())
}

/// Creates a token that's a copy of the saved sacrificed permanent.
fn create_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(sac) = cx.item.sacrificed_permanent else { return Some(()) };
    token_copy_modified(game, d, sac, cx.controller(), 1, &|_| {});
    if d.stopped() {
        return None;
    }
    Some(())
}
