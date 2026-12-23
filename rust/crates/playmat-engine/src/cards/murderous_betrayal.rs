//! Murderous Betrayal: "{B}{B}, Pay half your life, rounded up: Destroy target nonblack creature. It can't be
//! regenerated."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("MurderousBetrayal.MurderousBetrayalCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let life = game.player(cx.seat).life;
    if life < 1 {
        return true;
    }
    let to_pay = (life + (life % 2)) / 2;
    life >= to_pay
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let seat = cx.seat;
    let current = game.player(seat).life;
    let mut to_pay = if current <= 0 { 0 } else { (current + (current % 2)) / 2 };
    if to_pay <= 0 {
        return Some(true);
    }
    if cards::any_replacement(game, cards::EventType::PayLife) {
        let mut ev = cards::Event {
            amount: to_pay,
            source: Some(cx.source),
            ..cards::Event::new(cards::EventType::PayLife, seat)
        };
        if cards::replace_event(game, &mut ev, 0) {
            to_pay = 0;
        } else {
            to_pay = ev.amount.max(0);
        }
    }
    if to_pay > 0 {
        lose_life(game, seat, to_pay);
        let sources = game.trigger_sources();
        let fired = game.triggers(sources, |_, _, you, t| match t {
            Trigger::LifePaid { who } => Game::whose(who, you, seat),
            _ => false,
        });
        for mut t in fired {
            t.x = to_pay;
            game.pending.push(t);
        }
    }
    Some(true)
}
