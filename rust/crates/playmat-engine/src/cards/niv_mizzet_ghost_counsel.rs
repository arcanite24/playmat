//! Niv-Mizzet, Ghost Counsel: "Flying. Whenever you gain life, you may pay that much life. If you do, draw that many
//! cards. {T}: Each opponent loses 1 life and you gain 1 life."

use super::*;
use crate::card::{Amount, CostDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("NivMizzetGhostCounsel.NivMizzetGhostCounselEffect", apply)];

/// Offers to pay life equal to the amount of life gained (the trigger's `x`, matching SavedGainedLifeValue); if paid,
/// draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let life_gained = cx.item.x.max(0);
    let e = EffectDef::DoIfCostPaid {
        effect: Some(Box::new(EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(life_gained) })),
        cost: vec![CostDef::PayLifeCost { amount: life_gained }],
        also: Vec::new(),
        otherwise: Vec::new(),
        optional: true,
        mana_first: false,
        rollback: true,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
