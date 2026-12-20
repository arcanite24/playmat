//! Giant-Man, Gargantuan Genius: "At the beginning of your first main phase, add {G} for each creature you control
//! with power 4 or greater."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GiantManGargantuanGenius.GiantManGargantuanGeniusEffect", apply)];

/// Adds {G} to your mana pool for each creature you control with power 4 or greater.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
                && game.power_toughness(o).0 >= 4
        })
        .count();
    if count > 0 {
        game.player_mut(you).add_pool_mana(Mana::of(Color::G, count as u32), false, false);
    }
    Some(())
}
