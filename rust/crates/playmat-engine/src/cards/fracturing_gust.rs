//! Fracturing Gust: "Destroy all artifacts and enchantments. You gain 2 life for each permanent
//! destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FracturingGust.FracturingGustDestroyEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut destroyed = 0i32;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        if game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Enchantment) {
            let zcc = game.obj(p).zcc;
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                destroyed += 1;
            }
        }
    }
    state_based_actions(game);
    if destroyed > 0 {
        gain_life(game, cx.controller(), 2 * destroyed);
    }
    Some(())
}
