//! Moonlight Bargain: "Look at the top five cards of your library. For each card, put that card into your graveyard
//! unless you pay 2 life. Then put the rest into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoonlightBargain.MoonlightBargainEffect", apply)];

/// Looks at the top five cards of your library; for each, offers paying 2 life to put it into your hand instead of
/// your graveyard, then moves all kept cards to your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top_five: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if top_five.is_empty() {
        return Some(());
    }
    let cost = CostDef::PayLifeCost { amount: 2 };
    let mut to_hand: Vec<ObjId> = Vec::new();
    for card in top_five {
        if game.player(you).life >= 2 {
            let msg = format!("Put {} into your graveyard unless you pay 2 life", log::object(game, card));
            if choose_use(game, d, you, &msg)? && pay_cost(game, d, you, cx.source_id(), &cost) {
                to_hand.push(card);
            } else {
                game.move_to(card, Zone::Graveyard);
            }
        }
    }
    for card in to_hand {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
