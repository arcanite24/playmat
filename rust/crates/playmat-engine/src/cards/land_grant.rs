//! Land Grant: "If you have no land cards in hand, you may reveal your hand rather than pay Land Grant's mana cost."
//! (`LandGrantCondition`, `LandGrantReavealCost`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("LandGrant.LandGrantCondition", no_lands_in_hand),
    Handler::pay_cost("LandGrant.LandGrantReavealCost", can_pay, pay),
];

fn no_lands_in_hand(game: &Game, you: Seat, _source: ObjId) -> bool {
    !game.player(you).hand.iter().any(|&c| game.obj(c).def.types.contains(&CardType::Land))
}

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cards: Vec<(ObjId, Zone)> = game.player(cx.seat).hand.iter().map(|&c| (c, Zone::Hand)).collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source).zcc;
        game.revealed.push(crate::state::Revealed { source: cx.source, zcc, paren: false, cards });
    }
    Some(true)
}
