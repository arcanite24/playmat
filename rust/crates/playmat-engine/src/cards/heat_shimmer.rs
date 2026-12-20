//! Heat Shimmer: "Create a token that's a copy of target creature, except it has haste and 'At the beginning of the
//! end step, exile this permanent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeatShimmer.HeatShimmerEffect", apply)];

/// Creates a token copy of the target creature with haste and exiles it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let controller = cx.controller();
    let made = token_copy_with(game, d, target, controller, None, true);
    let Some(&tok) = made.first() else { return Some(()) };
    let zcc = game.obj(tok).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile that permanent.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(tok, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    Some(())
}
