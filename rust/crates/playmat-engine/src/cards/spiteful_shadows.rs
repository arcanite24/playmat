//! Spiteful Shadows: "Enchant creature. Whenever enchanted creature is dealt damage, it deals that much damage to
//! its controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpitefulShadows.SpitefulShadowsEffect", apply)];

/// Deals damage equal to the triggering damage amount from the enchanted creature (using LKI if it already left) to
/// its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let perm = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(perm) = perm else { return Some(()) };
    let ctrl = game.obj(perm).controller;
    deal_damage(game, perm, Target::Player(ctrl), amount, false);
    Some(())
}
