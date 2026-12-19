//! Pain for All: "When this Aura enters, enchanted creature deals damage equal to its power to any other target.
//! Whenever enchanted creature is dealt damage, it deals that much damage to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PainForAll.PainForAllFirstEffect", first_damage),
    Handler::effect("PainForAll.PainForAllSecondEffect", second_damage),
];

/// Enchanted creature (or its LKI) deals damage equal to its power to the targeted permanent or player.
fn first_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let s = game.obj(src);
    let attached = if s.zone == Zone::Battlefield { s.attached_to } else { s.lki_attached_to };
    let Some((crea, _)) = attached else { return Some(()) };
    let Some(to) = cx.target(0) else { return Some(()) };
    let power = if game.obj(crea).zone == Zone::Battlefield {
        game.power_toughness(crea).0
    } else {
        game.obj(crea).lki_def.as_ref().map_or(game.obj(crea).def.power, |d| d.power)
    };
    if power > 0 {
        deal_damage(game, crea, to, power, false);
    }
    Some(())
}

/// The enchanted creature that was dealt damage (or its LKI) deals that much damage to each opponent.
fn second_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(crea) = cx.obj(0) else { return Some(()) };
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let you = cx.controller();
    for p in 0..game.seats() {
        if p != you {
            deal_damage(game, crea, Target::Player(p), damage, false);
        }
    }
    Some(())
}
