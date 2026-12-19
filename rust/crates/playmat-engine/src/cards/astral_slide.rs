//! Astral Slide: "Whenever a player cycles a card, you may exile target creature. If you do, return that card to the
//! battlefield under its owner's control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AstralSlide.AstralSlideEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(p, Zone::Exile);
    if game.obj(p).zone == Zone::Exile {
        let zcc = game.obj(p).zcc;
        let delayed = Delayed {
            rule: "Return that card to the battlefield under its owner's control at the beginning of the next end step.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
                tapped: false,
                owner: true,
                from_exile: true,
                transformed: false,
                counters: None,
                attacking: false,
            }],
            source_zcc: cx.source.1,
            fixed: vec![(p, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    }
    Some(())
}
