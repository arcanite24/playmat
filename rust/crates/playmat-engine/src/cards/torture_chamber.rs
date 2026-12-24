//! Torture Chamber: "At the beginning of your upkeep, put a pain counter on Torture Chamber. At the beginning of your
//! end step, Torture Chamber deals damage to you equal to the number of pain counters on it. {1}, {T}, Remove all
//! pain counters from Torture Chamber: Torture Chamber deals damage to target creature equal to the number of pain
//! counters removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("TortureChamber.RemoveAllCountersSourceCost", can_pay, pay),
    Handler::effect("TortureChamber.TortureChamberEffect2", deal_removed_damage),
];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(false);
    }
    let removed = game.obj(cx.source).counter("pain").max(0);
    if removed > 0 {
        game.obj_mut(cx.source).counters.retain(|(n, _)| n != "pain");
    }
    if let Some(top) = Arc::make_mut(&mut game.stack).last_mut() {
        if top.card == cx.source && top.ability.is_some() {
            top.x = removed;
        }
    }
    Some(true)
}

fn deal_removed_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield && cx.item.x > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(target), cx.item.x, false);
    }
    Some(())
}
