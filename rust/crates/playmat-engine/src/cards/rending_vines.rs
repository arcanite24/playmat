//! Rending Vines: "Destroy target artifact or enchantment if its mana value is less than or equal to the number of
//! cards in your hand. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RendingVines.RendingVinesEffect", apply)];

/// Destroys the targeted artifact or enchantment if its mana value is at most the controller's hand size.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(perm).def.mana_value() as usize <= game.player(you).hand.len() {
        destroy(game, perm);
    }
    Some(())
}
