//! Protection Racket: "At the beginning of your upkeep, repeat the following process for each opponent in turn order.
//! Reveal the top card of your library. That player may pay life equal to that card's mana value. If they do, exile
//! that card. Otherwise, put it into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProtectionRacket.ProtectionRacketEffect", apply)];

/// For each opponent in turn order, reveals the controller's top card and lets them pay life equal to its MV to exile it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for opp in game.opponents_of(you) {
        let Some(&card) = game.player(you).library.first() else {
            continue;
        };
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let mv = game.obj(card).def.mana_value() as i32;
        let name = game.obj(card).name();
        let can_pay_life = game.player(opp).life >= mv;
        let exiled = if can_pay_life && choose_use(game, d, opp, &format!("Pay {mv} life to exile {name}?"))? {
            if !pay_cost(game, d, opp, src, &CostDef::PayLifeCost { amount: mv }) {
                return None;
            }
            game.move_to(card, Zone::Exile);
            true
        } else {
            false
        };
        if !exiled {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
