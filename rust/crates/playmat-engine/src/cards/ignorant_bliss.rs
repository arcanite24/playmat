//! Ignorant Bliss: "Exile all cards from your hand face down. At the beginning of the next end step, return those
//! cards to your hand, then draw a card."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("IgnorantBliss.IgnorantBlissEffect", apply)];

/// Exiles all cards from the controller's hand face down into this spell's exile zone and schedules a delayed trigger
/// at the beginning of the next end step to return them to their owner's hand and draw a card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    for c in hand {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.face_down = true;
            o.exiled_face_down = true;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return the exiled card to its owner's hand. Draw a card."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![
            EffectDef::ReturnFromExileForSourceEffect { zone: "hand".into() },
            EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(1) },
        ],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
