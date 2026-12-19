//! Cellar Door: "{3}, {T}: Target player puts the bottom card of their library into their graveyard. If it's a
//! creature card, you create a 2/2 black Zombie creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CellarDoor.CellarDoorEffect", apply).tokens(&["ZombieToken"])];

/// Moves the bottom card of target player's library to their graveyard; if it is a creature card, creates a
/// 2/2 black Zombie token for the ability's controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let Some(&card) = game.player(player).library.last() else {
        return Some(());
    };
    let is_creature = game.obj(card).is(CardType::Creature);
    game.move_to(card, Zone::Graveyard);
    if is_creature {
        if let Some(zombie) = cx.tokens.first() {
            cx.create_tokens(game, d, zombie, 1);
        }
    }
    Some(())
}
