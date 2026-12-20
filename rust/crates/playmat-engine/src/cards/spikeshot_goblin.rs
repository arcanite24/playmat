//! Spikeshot Goblin: "{R}, {T}: Spikeshot Goblin deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpikeshotGoblin.SpikeshotGoblinEffect", apply)];

/// Deals damage equal to Spikeshot Goblin's power (using LKI if it left the battlefield) to any target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let damage = game.power_toughness(src).0;
    if let Some(target) = cx.target(0) {
        match target {
            Target::Obj(perm) if game.obj(perm).zone == Zone::Battlefield => {
                deal_damage(game, src, Target::Obj(perm), damage, false);
            }
            Target::Player(p) => {
                deal_damage(game, src, Target::Player(p), damage, false);
            }
            _ => {}
        }
    }
    Some(())
}
