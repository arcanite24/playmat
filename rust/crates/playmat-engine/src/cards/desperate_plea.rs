//! Desperate Plea: "As an additional cost to cast this spell, sacrifice a creature. Choose one or both - Return
//! target creature card from your graveyard to the battlefield if its power is less than or equal to the sacrificed
//! creature's power. Destroy target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DesperatePlea.DesperatePleaEffect", apply)];

/// Returns the target creature card from your graveyard to the battlefield if its power is less than or equal to the
/// sacrificed creature's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let card_power = game.power_toughness(card).0;
    let sacrificed_power = cx.item.sacrificed_stats[0];
    if card_power <= sacrificed_power {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
