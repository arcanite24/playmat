//! Mana Echoes: "Whenever a creature enters, you may add an amount of {C} equal to the number of creatures you control
//! that share a creature type with it."

use super::*;
use super::invasion_of_new_capenna::share_creature_types;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaEchoes.ManaEchoesEffect", apply)];

/// Adds {C} equal to the number of creatures you control that share a creature type with the entering creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out
                && game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
                && share_creature_types(game, permanent, o)
        })
        .count() as u32;
    if count > 0 {
        game.player_mut(you).mana_pool.colorless += count;
    }
    Some(())
}
