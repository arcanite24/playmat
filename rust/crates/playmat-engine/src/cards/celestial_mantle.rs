//! Celestial Mantle: "Enchant creature. Enchanted creature gets +3/+3. Whenever enchanted creature deals combat
//! damage to a player, double its controller's life total."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CelestialMantle.CelestialMantleAbility",
        "new DealsDamageToAPlayerAttachedTriggeredAbility(new CelestialMantleEffect(), \"enchanted creature\", false, false, true)",
        any_batch,
    ),
    Handler::effect("CelestialMantle.CelestialMantleEffect", apply),
];

/// Matches XMage's `CelestialMantleEffect`: `source.getControllerId()` gains life equal to their current life total.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life = game.player(you).life;
    if life > 0 {
        gain_life(game, you, life);
    }
    Some(())
}
