//! Impelled Giant: "Tap an untapped red creature you control other than Impelled Giant: Impelled Giant gets +X/+0
//! until end of turn, where X is the power of the creature tapped this way."

use super::*;
use crate::card::{Amount, Duration};

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("ImpelledGiant.ImpelledGiantCost", can_pay, pay).filters(&["filter"]),
    Handler::effect("ImpelledGiant.ImpelledGiantBoostEffect", boost),
];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).tapped && game.filter_matches(filter, cx.seat, Some(cx.source), id))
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
    let chosen = pick_objects(game, d, cx.seat, &cands, 1, 1)?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).tapped {
        return Some(false);
    }
    tap(game, target);
    let power = game.power_toughness(target).0;
    if let Some(top) = Arc::make_mut(&mut game.stack)
        .last_mut()
        .filter(|t| t.card == cx.source && t.ability.is_some())
    {
        top.x = power;
    }
    Some(true)
}

fn boost(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    cx.run(
        game,
        d,
        &[EffectDef::BoostSourceEffect {
            power: Amount::Fixed(amount),
            toughness: Amount::Fixed(0),
            duration: Duration::EndOfTurn,
        }],
    );
    Some(())
}
