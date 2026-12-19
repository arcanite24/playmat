//! Living Inferno: "{T}: Living Inferno deals damage equal to its power divided as you choose among any number of
//! target creatures. Each of those creatures deals damage equal to its power to Living Inferno."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LivingInferno.LivingInfernoEffect", apply)];

/// Deals divided damage to each legal target creature, then each of those creatures deals damage equal to its power to
/// Living Inferno if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(first_targets) = cx.item.targets.first() else { return Some(()) };
    let legal_objs = cx.objs(0);
    let src = cx.source_id();
    let mut damaged = Vec::new();
    for (t, &amt) in first_targets.iter().zip(cx.item.target_amounts.iter()) {
        if let Target::Obj(c) = *t {
            if legal_objs.contains(&c) && game.obj(c).zone == Zone::Battlefield {
                damaged.push(c);
                if amt > 0 {
                    deal_damage(game, src, Target::Obj(c), amt, false);
                }
            }
        }
    }
    if cx.source_on_battlefield(game) {
        for c in damaged {
            let p = game.power_toughness(c).0;
            if p > 0 {
                deal_damage(game, c, Target::Obj(src), p, false);
            }
        }
    }
    Some(())
}
