//! Thunderheads: "Create a 3/3 blue Weird creature token with defender and flying. Exile it at the beginning of the
//! next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Thunderheads.ThunderheadsEffect", apply).tokens(&["WeirdToken"])];

/// Creates a 3/3 blue Weird token with defender and flying and schedules exiling it at the beginning of the next
/// end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before = game.objs.len();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    if !made.is_empty() {
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, exile those tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: made,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    }
    Some(())
}
