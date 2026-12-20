//! March of the Droids: "Remove all repair counters from all cards in your graveyard. Return each card with a
//! repair counter removed this way from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MarchOfTheDroids.MarchOfTheDroidsEffect", apply)];

/// Removes all repair counters from owned cards in the controller's graveyard and returns those cards to the
/// battlefield under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    let mut to_return = Vec::new();
    for card in gy {
        let o = game.obj(card);
        if o.owner == you {
            let count = o.counter("repair");
            if count > 0 {
                to_return.push(card);
                let ob = game.obj_mut(card);
                ob.add_counters("repair", -count);
                ob.counters.retain(|(_, n)| *n > 0);
            }
        }
    }
    for card in to_return {
        if game.obj(card).zone == Zone::Graveyard {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
