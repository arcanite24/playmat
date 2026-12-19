//! Disorder in the Court: "Exile X target creatures, then investigate X times. Return the exiled cards to the battlefield tapped under their owners' control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DisorderInTheCourt.DisorderInTheCourtEffect", apply)
    .tokens(&["ClueArtifactToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let mut exiled = Vec::new();
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Battlefield {
            let is_token = game.obj(o).token;
            game.move_to(o, Zone::Exile);
            if !is_token && game.obj(o).zone == Zone::Exile {
                let zcc = game.obj(o).zcc;
                game.obj_mut(o).exiled_with = Some((src, src_zcc));
                exiled.push((o, zcc));
            }
        }
    }
    let x = cx.item.x.max(0);
    if let Some(clue) = cx.tokens.first().filter(|_| x > 0) {
        cx.create_tokens(game, d, clue, x);
    }
    if !exiled.is_empty() {
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, return those cards to the battlefield tapped under their owners' control.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: exiled,
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(src, controller)
        });
    }
    Some(())
}
