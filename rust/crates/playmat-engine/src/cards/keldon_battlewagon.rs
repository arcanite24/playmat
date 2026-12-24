//! Keldon Battlewagon: "Tap an untapped creature you control: Keldon Battlewagon gets +X/+0 until end of turn, where
//! X is the power of the creature tapped this way."

use super::*;
use crate::card::{Amount, Duration};

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("KeldonBattlewagon.KeldonBattlewagonCost", can_pay, pay).filters(&["filter"]),
    Handler::effect("KeldonBattlewagon.KeldonBattlewagonBoostEffect", apply),
];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else { return Vec::new() };
    game.battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.filter_matches(filter, cx.seat, Some(cx.source), p))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !candidates(game, cx).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cands = candidates(game, cx);
    if cands.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &cands, &cands, 1, 1, "Tap an untapped creature you control")?;
    let Some(&creature) = chosen.first() else { return Some(false) };
    tap(game, creature);
    let power = game.power_toughness(creature).0;
    if let Some(top) = Arc::make_mut(&mut game.stack).last_mut().filter(|t| t.card == cx.source) {
        top.tapped_for_cost.push(creature);
        top.x = power;
    }
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let amount = if let Some(&tapped) = cx.item.tapped_for_cost.first() {
        if game.obj(tapped).zone == Zone::Battlefield {
            game.power_toughness(tapped).0
        } else {
            game.obj(tapped).power_lki.unwrap_or(cx.item.x)
        }
    } else {
        cx.item.x
    };
    let eff = EffectDef::BoostSourceEffect {
        power: Amount::Fixed(amount),
        toughness: Amount::Fixed(0),
        duration: Duration::EndOfTurn,
    };
    cx.run(game, d, &[eff]);
    Some(())
}
