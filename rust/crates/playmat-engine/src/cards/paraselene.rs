//! Paraselene: "Destroy all enchantments. You gain 1 life for each enchantment destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Paraselene.ParaseleneEffect", apply)];

/// Destroys all enchantments on the battlefield and grants the controller 1 life for each enchantment destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let enchantments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Enchantment))
        .collect();
    let mut destroyed = 0i32;
    for p in enchantments {
        let before_zone = game.obj(p).zone;
        let before_zcc = game.obj(p).zcc;
        destroy_with(game, p, false);
        if game.obj(p).zone != before_zone || game.obj(p).zcc != before_zcc {
            destroyed += 1;
        }
    }
    if destroyed > 0 {
        gain_life(game, you, destroyed);
    }
    Some(())
}
