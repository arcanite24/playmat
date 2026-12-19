//! Wretched Banquet: "Destroy target creature if it has the least power or is tied for least power among creatures on
//! the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WretchedBanquet.WretchedBanquetEffect", apply)];

/// Destroys the target creature if its power is at most the minimum power among active creatures on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_power = game.power_toughness(target).0;
    let mut min_power = target_power.saturating_add(1);
    for c in game.battlefield.iter().copied() {
        if game.has_type(c, CardType::Creature) && !game.obj(c).phased_out {
            let p = game.power_toughness(c).0;
            if p < min_power {
                min_power = p;
            }
        }
    }
    if target_power <= min_power {
        destroy_with(game, target, true);
    }
    Some(())
}
