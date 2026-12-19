//! Animal Boneyard: "Enchanted land has '{T}, Sacrifice a creature: You gain life equal to that creature's
//! toughness.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnimalBoneyard.AnimalBoneyardEffect", apply)];

/// Gain life equal to the toughness of the creature sacrificed to pay the cost (as it last was on the battlefield).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let toughness = cx.item.sacrificed_toughness.unwrap_or(0);
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
