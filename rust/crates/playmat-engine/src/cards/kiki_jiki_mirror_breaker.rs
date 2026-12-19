//! Kiki-Jiki, Mirror Breaker: "Haste. {T}: Create a token that's a copy of target nonlegendary creature you control,
//! except it has haste. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KikiJikiMirrorBreaker.KikiJikiMirrorBreakerEffect", apply)];

/// Creates a token copy of the target creature with haste and schedules it to be sacrificed at the beginning of the
/// next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let made = token_copy_with(game, d, target, you, None, true);
    if d.stopped() {
        return None;
    }
    if !made.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice the token copies.".into(),
            sacrifice: made.iter().map(|t| (*t, game.obj(*t).zcc)).collect(),
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source_id(), you)
        });
    }
    Some(())
}
