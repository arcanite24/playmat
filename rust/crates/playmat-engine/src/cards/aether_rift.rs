//! Aether Rift: "At the beginning of your upkeep, discard a card at random. If you discard a creature card this way,
//! return it from your graveyard to the battlefield unless any player pays 5 life."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("AetherRift.AetherRiftEffect", apply)];

/// Discard a card at random; if it's a creature card, return it from graveyard to battlefield unless any player pays
/// 5 life (asked in turn order starting with the controller).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discarded = discard_at_random(game, you, 1);
    let Some(&card) = discarded.first() else { return Some(()) };
    if !game.has_type(card, CardType::Creature) {
        return Some(());
    }
    let msg = format!("Pay 5 life to prevent {} to return from graveyard to battlefield?", log::object(game, card));
    let cost = CostDef::PayLifeCost { amount: 5 };
    let mut paid = false;
    for offset in 0..game.seats() {
        let payer = (you + offset) % game.seats();
        if game.player(payer).lost {
            continue;
        }
        if can_pay_cost(game, payer, cx.source_id(), &cost)
            && choose_use(game, d, payer, &msg)?
            && pay_cost(game, d, payer, cx.source_id(), &cost)
        {
            paid = true;
            break;
        }
    }
    if !paid {
        let ret = EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: false,
            owner: false,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        };
        cx.run_on(game, d, &[ret], vec![Target::Obj(card)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
