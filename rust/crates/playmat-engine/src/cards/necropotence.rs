//! Necropotence:
//! - "Skip your draw step."
//! - "Whenever you discard a card, exile that card from your graveyard."
//! - "Pay 1 life: Exile the top card of your library face down. Put that card into your hand at the beginning of your
//!   next end step."

use super::*;
use crate::state::Delayed;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Necropotence.NecropotenceTriggeredAbility",
        "new DiscardCardControllerTriggeredAbility($0, false)",
        any_batch,
    ),
    Handler::effect("Necropotence.NecropotenceEffect", exile_top_face_down),
];

fn exile_top_face_down(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    game.obj_mut(card).exiled_face_down = true;
    game.obj_mut(card).exiled_with = Some(cx.source);
    let delayed = Delayed {
        rule: "At the beginning of your next end step, put that face down card into your hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_your_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), you)
    });
    Some(())
}
