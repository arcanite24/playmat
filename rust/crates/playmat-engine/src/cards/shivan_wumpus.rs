//! Shivan Wumpus: "When Shivan Wumpus enters the battlefield, any player may sacrifice a land. If a player does,
//! put Shivan Wumpus on top of its owner's library."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ShivanWumpus.ShivanWumpusEffect", apply).filters(&["StaticFilters.FILTER_LAND"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let cost = CostDef::SacrificeTargetCost { filter: cx.filters.first()?.clone(), amount: 1 };
    let seats = game.seats();
    let mut paid = false;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if can_pay_cost(game, p, src, &cost) && choose_use(game, d, p, "Sacrifice a land?")? {
            if pay_cost(game, d, p, src, &cost) {
                paid = true;
            } else if d.stopped() {
                return None;
            }
        }
    }
    let owner = game.obj(src).owner;
    if paid && cx.source_on_battlefield(game) && !put_on_library(game, d, owner, &[src], true, false) {
        return None;
    }
    Some(())
}
