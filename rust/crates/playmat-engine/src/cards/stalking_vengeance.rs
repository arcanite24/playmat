//! Stalking Vengeance: "Haste. Whenever another creature you control dies, it deals damage equal to its power to
//! target player or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StalkingVengeance.StalkingVengeanceDamageEffect", apply)];

/// Has the dying creature (using last-known power) deal damage equal to its power to the targeted player or
/// planeswalker.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let died = cx.item.died.map(|(o, _)| o).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(died) = died else { return Some(()) };
    let Some(target) = cx.target(0) else { return Some(()) };
    let power = if game.obj(died).zone == Zone::Battlefield {
        game.power_toughness(died).0
    } else {
        game.obj(died).power_lki.unwrap_or(0)
    };
    if power > 0 {
        deal_damage(game, died, target, power, false);
    }
    Some(())
}
