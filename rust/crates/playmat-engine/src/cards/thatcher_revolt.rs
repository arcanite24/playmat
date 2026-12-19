//! Thatcher Revolt: "Create three 1/1 red Human creature tokens with haste. Sacrifice those tokens at the beginning
//! of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ThatcherRevolt.ThatcherRevoltEffect", apply).tokens(&["ThatcherHumanToken"])];

/// Creates three 1/1 red Human tokens with haste and schedules a delayed trigger to sacrifice them at the beginning
/// of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(tok) = cx.tokens.first() else {
        return Some(());
    };
    let before = game.objs.len();
    cx.create_tokens(game, d, tok, 3);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    if !made.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, that permanent's controller sacrifices it.".into(),
            sacrifice: made,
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
    }
    Some(())
}
