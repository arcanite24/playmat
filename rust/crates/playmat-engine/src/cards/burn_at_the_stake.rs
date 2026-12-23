//! Burn at the Stake: "As an additional cost to cast Burn at the Stake, tap any number of untapped creatures you
//! control. Burn at the Stake deals damage to any target equal to three times the number of creatures tapped this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "BurnAtTheStake.BurnAtTheStakeEffect",
    apply,
)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x * 3;
    if let Some(target) = cx.target(0) {
        deal_damage(game, cx.source_id(), target, amount, false);
    }
    Some(())
}
