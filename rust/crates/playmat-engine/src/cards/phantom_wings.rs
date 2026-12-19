//! Phantom Wings: "Enchant creature. Enchanted creature has flying. Sacrifice Phantom Wings: Return enchanted creature
//! to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhantomWings.PhantomWingsReturnEffect", apply)];

/// Returns the creature this Aura was attached to (using LKI since the Aura was sacrificed as a cost) to its owner's
/// hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let o = game.obj(cx.source_id());
    let attached = if o.zone == Zone::Battlefield { o.attached_to } else { o.lki_attached_to };
    let Some((creature, _)) = attached else {
        return Some(());
    };
    if game.obj(creature).zone == Zone::Battlefield {
        game.move_to(creature, Zone::Hand);
    }
    Some(())
}
