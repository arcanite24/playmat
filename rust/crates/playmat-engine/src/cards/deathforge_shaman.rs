//! Deathforge Shaman: "When Deathforge Shaman enters, it deals damage to target player or planeswalker equal to twice the number of times it was kicked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathforgeShaman.DeathforgeShamanEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let damage = game.kicked_count_of(cx.source_id()) as i32 * 2;
    deal_damage(game, cx.source_id(), target, damage, false);
    Some(())
}
