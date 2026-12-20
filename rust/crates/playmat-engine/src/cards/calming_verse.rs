//! Calming Verse: "Destroy all enchantments you don't control. Then if you control an untapped land, destroy all
//! enchantments you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CalmingVerse.CalmingVerseEffect", apply)];

/// Destroys all enchantments the controller doesn't control, then destroys all enchantments they control if they
/// control an untapped land.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            !game.obj(*o).phased_out
                && game.obj(*o).controller != controller
                && game.has_type(*o, CardType::Enchantment)
        })
        .collect();
    for p in others {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    let has_untapped_land = game.battlefield.iter().copied().any(|o| {
        !game.obj(o).phased_out
            && game.obj(o).controller == controller
            && game.has_type(o, CardType::Land)
            && !game.obj(o).tapped
    });
    if has_untapped_land {
        let own: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                !game.obj(*o).phased_out
                    && game.obj(*o).controller == controller
                    && game.has_type(*o, CardType::Enchantment)
            })
            .collect();
        for p in own {
            if game.obj(p).zone == Zone::Battlefield {
                destroy(game, p);
            }
        }
    }
    Some(())
}
