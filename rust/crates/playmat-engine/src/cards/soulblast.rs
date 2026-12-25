//! Soulblast: "As an additional cost to cast this spell, sacrifice all creatures you control. Soulblast deals damage
//! to any target equal to the total power of the sacrificed creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Soulblast.SoulblastEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let power = cx.item.sacrificed_stats[0];
    if power > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, power, false);
        }
    }
    Some(())
}
