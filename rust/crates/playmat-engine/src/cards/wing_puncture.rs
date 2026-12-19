//! Wing Puncture: "Target creature you control deals damage equal to its power to target creature with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WingPuncture.WingPunctureEffect", apply)];

/// First targeted creature (or its LKI if it left the battlefield) deals damage equal to its power to the second
/// targeted creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let attacker = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = *t {
                Some(o)
            } else {
                None
            }
        })
    });
    let (Some(attacker), Some(target)) = (attacker, cx.obj(1)) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = if game.obj(attacker).zone == Zone::Battlefield {
        game.power_toughness(attacker).0
    } else {
        game.obj(attacker).power_lki.unwrap_or_else(|| game.power_toughness(attacker).0)
    };
    if power > 0 {
        deal_damage(game, attacker, Target::Obj(target), power, false);
    }
    Some(())
}
