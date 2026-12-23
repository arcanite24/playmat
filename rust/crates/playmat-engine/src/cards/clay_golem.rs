//! Clay Golem: "{6}, Roll a d8: Monstrosity X, where X is the result.
//! Berserk - When Clay Golem becomes monstrous, destroy target permanent."
//! (`ClayGolemCost`, `ClayGolemEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("ClayGolem.ClayGolemCost", can_pay, pay),
    Handler::effect("ClayGolem.ClayGolemEffect", apply),
];

const ROLL_KEY: &str = "ClayGolem.lastRoll";

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let roll = roll_die(game, cx.seat, 8, cx.source);
    if let Some(entry) = game.watch.card_watch.iter_mut().find(|(k, id, _)| k == ROLL_KEY && *id == cx.source) {
        entry.2 = roll;
    } else {
        game.watch.card_watch.push((ROLL_KEY.to_string(), cx.source, roll));
    }
    Some(true)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).marks.iter().any(|m| m == "monstrous") {
        return Some(());
    }
    let x = game
        .watch
        .card_watch
        .iter()
        .find(|(k, id, _)| k == ROLL_KEY && *id == src)
        .map_or(0, |(_, _, v)| *v);
    if x > 0 {
        add_counters_by(game, src, "+1/+1", x, Some(cx.controller()));
    }
    game.obj_mut(src).marks.push("monstrous".into());
    let fired = game.triggers([src], |_, s, _, t| matches!(t, Trigger::BecomesMonstrous) && s == src);
    game.pending.extend(fired);
    Some(())
}
