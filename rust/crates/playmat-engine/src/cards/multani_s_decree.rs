//! Multani's Decree: "Destroy all enchantments. You gain 2 life for each enchantment destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MultanisDecree.MultanisDecreeDestroyEffect", apply)];

/// Destroys every enchantment on the battlefield and gains 2 life for each enchantment destroyed this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let enchantments: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Enchantment)).collect();
    let mut destroyed = 0i32;
    for p in enchantments {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let before_zcc = game.obj(p).zcc;
        destroy(game, p);
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != before_zcc {
            destroyed += 1;
        }
    }
    if destroyed > 0 {
        gain_life(game, you, destroyed * 2);
    }
    Some(())
}
