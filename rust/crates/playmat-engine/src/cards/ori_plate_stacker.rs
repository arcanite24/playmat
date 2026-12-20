//! Ori, Plate Stacker: "When Ori enters, destroy all artifacts and enchantments your opponents control. You gain 1
//! life for each permanent destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OriPlateStacker.OriPlateStackerEffect", apply)];

/// Destroys all artifacts and enchantments controlled by opponents and gains 1 life for each permanent destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.phased_out
                && o.controller != you
                && (game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Enchantment))
        })
        .map(|p| (p, game.obj(p).zcc))
        .collect();
    let mut destroyed = 0i32;
    for (p, zcc) in targets {
        if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 {
        gain_life(game, you, destroyed);
    }
    Some(())
}
