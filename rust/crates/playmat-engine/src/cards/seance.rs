//! Seance: "At the beginning of each upkeep, you may exile target creature card from your graveyard. If you do, create
//! a token that's a copy of that card, except it's a Spirit in addition to its other types. Exile it at the beginning
//! of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Seance.SeanceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let you = cx.controller();
    game.move_to(card, Zone::Exile);
    let made = token_copy_modified(game, d, card, you, 1, &|def| {
        if !def.subtypes.iter().any(|s| s == "Spirit") {
            def.subtypes.push("Spirit".into());
        }
    });
    if !made.is_empty() {
        let fixed: Vec<(ObjId, u32)> = made.iter().map(|&t| (t, game.obj(t).zcc)).collect();
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile it.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
