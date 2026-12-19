//! Stunning Strike: "Flash. Enchant creature. When Stunning Strike enters the battlefield, tap enchanted creature
//! and remove it from combat. As long as enchanted creature isn't legendary, it doesn't untap during its
//! controller's untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StunningStrike.StunningStrikeEffect", apply)];

/// Taps the enchanted creature and removes it from combat.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((target, zcc)) = game.obj(cx.source.0).attached_to else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield && game.obj(target).zcc == zcc {
        tap(game, target);
        remove_from_combat(game, target);
    }
    Some(())
}
