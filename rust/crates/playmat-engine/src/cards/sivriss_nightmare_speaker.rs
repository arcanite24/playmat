//! Sivriss, Nightmare Speaker: "{T}, Sacrifice another creature or an artifact: For each opponent, you mill a card,
//! then return that card from your graveyard to your hand unless that player pays 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SivrissNightmareSpeaker.SivrissNightmareSpeakerEffect", apply)];

/// For each opponent, mills one card from the controller's library and returns it to the controller's hand unless
/// that opponent pays 3 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let pay_life = CostDef::PayLifeCost { amount: 3 };
    for opp in game.opponents_of(you) {
        let top = game.player(you).library.first().copied();
        if let Some(c) = top {
            note(game, EventKind::Milled, Some(you), None, None, 1);
            game.move_to(c, Zone::Graveyard);
        }
        let paid = if game.player(opp).life >= 3 && choose_use(game, d, opp, "Pay 3 life?")? {
            pay_cost(game, d, opp, src, &pay_life)
        } else {
            false
        };
        if d.stopped() {
            return None;
        }
        if !paid {
            if let Some(c) = top {
                if game.obj(c).zone == Zone::Graveyard {
                    game.move_to(c, Zone::Hand);
                }
            }
        }
    }
    Some(())
}
