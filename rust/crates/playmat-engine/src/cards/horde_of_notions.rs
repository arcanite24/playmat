//! Horde of Notions: "{W}{U}{B}{R}{G}: You may play target Elemental card from your graveyard without paying its mana
//! cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HordeOfNotions.HordeOfNotionsEffect", apply)];

/// Offers to cast the targeted Elemental card from the controller's graveyard without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let controller = cx.controller();
    let msg = format!("Play {} from your graveyard for free?", game.obj(card).name());
    if !choose_use(game, d, controller, &msg)? {
        return Some(());
    }
    cast_free_face(game, d, controller, card);
    if d.stopped() {
        return None;
    }
    Some(())
}
