//! Angelic Favor: "Create a 4/4 white Angel creature token with flying. Exile it at the beginning of the next end
//! step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AngelicFavor.AngelicFavorEffect", apply)
    .effects(&["new CreateTokenEffect(new AngelToken())"])];

/// Creates the Angel token, then schedules a delayed trigger to exile the created token(s) at the beginning of the
/// next end step (`exileTokensCreatedAtNextEndStep`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    cx.run_on(game, d, &cx.effects[..1], Vec::new());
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
