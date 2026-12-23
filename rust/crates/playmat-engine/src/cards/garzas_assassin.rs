//! Garza's Assassin: "Sacrifice Garza's Assassin: Destroy target nonblack creature. Recover - Pay half your life,
//! rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("GarzasAssassin.GarzasAssassinCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let life = game.player(cx.seat).life;
    life < 1 || !cards::any_replacement(game, cards::EventType::PayLife) || life >= (life + life % 2) / 2
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let life = game.player(cx.seat).life;
    let mut to_pay = if life > 0 { (life + life % 2) / 2 } else { 0 };
    if to_pay <= 0 {
        return Some(true);
    }
    if cards::any_replacement(game, cards::EventType::PayLife) {
        let mut ev = cards::Event {
            amount: to_pay,
            source: Some(cx.source),
            ..cards::Event::new(cards::EventType::PayLife, cx.seat)
        };
        if cards::replace_event(game, &mut ev, 0) {
            to_pay = 0;
        } else {
            to_pay = ev.amount.max(0);
        }
    }
    if to_pay > 0 {
        lose_life_by(game, cx.seat, to_pay, Some(cx.source), false);
    }
    Some(true)
}
