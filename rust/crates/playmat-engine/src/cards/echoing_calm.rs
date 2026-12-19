//! Echoing Calm: "Destroy target enchantment and all other enchantments with the same name as that enchantment."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingCalm.EchoingCalmEffect", apply)];

/// Destroys the targeted enchantment and, if its name is not empty, every other enchantment on the battlefield sharing
/// that name.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    destroy(game, target);
    if !name.is_empty() {
        for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
            if p != target
                && game.obj(p).zone == Zone::Battlefield
                && !game.obj(p).phased_out
                && game.has_type(p, CardType::Enchantment)
                && game.obj(p).name() == name
            {
                destroy(game, p);
            }
        }
    }
    Some(())
}
