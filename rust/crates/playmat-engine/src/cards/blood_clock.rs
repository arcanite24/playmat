//! Blood Clock: "At the beginning of each player's upkeep, that player returns a permanent they control to its
//! owner's hand unless they pay 2 life."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodClock.BloodClockEffect", apply)];

/// That player may pay 2 life; if they don't, they choose a permanent they control (not targeted) and return it to
/// its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let cost = CostDef::PayLifeCost { amount: 2 };
    if can_pay_cost(game, player, cx.source_id(), &cost) {
        let msg = "Pay 2 life? If you don't, return a permanent you control to its owner's hand.";
        if choose_use(game, d, player, msg)? && pay_cost(game, d, player, cx.source_id(), &cost) {
            return Some(());
        }
    }
    let controlled: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player)
        .collect();
    if controlled.is_empty() {
        return Some(());
    }
    let rule = "permanent you control to return to its owner's hand";
    let chosen = choose_cards(game, d, player, &controlled, &controlled, 1, 1, rule)?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Hand);
        }
    }
    Some(())
}
