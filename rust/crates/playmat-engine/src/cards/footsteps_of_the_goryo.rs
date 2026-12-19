//! Footsteps of the Goryo: "Return target creature card from your graveyard to the battlefield. Sacrifice that
//! creature at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FootstepsOfTheGoryo.FootstepsOfTheGoryoEffect", apply)];

/// Returns the target creature card from your graveyard to the battlefield and schedules a delayed trigger to
/// sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, Sacrifice that creature at the beginning of next end step."
                .into(),
            sacrifice: vec![(card, zcc)],
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
