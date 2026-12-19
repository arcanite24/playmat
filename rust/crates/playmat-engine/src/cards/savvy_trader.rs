//! Savvy Trader: "When Savvy Trader enters, exile target permanent card from your graveyard. You may play that card for
//! as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SavvyTrader.SavvyTraderEffect", apply)];

/// Exiles the target permanent card from the graveyard and grants its controller permission to play it while it
/// remains exiled.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
    }
    Some(())
}
