//! Enslave: "At the beginning of your upkeep, enchanted creature deals 1 damage to its owner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Enslave.EnslaveEffect", apply)];

/// The attached creature (using last known attachment if Enslave left) deals 1 damage to its owner.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((attached, _)) = attached else { return Some(()) };
    let owner = game.obj(attached).owner;
    deal_damage(game, attached, Target::Player(owner), 1, false);
    Some(())
}
