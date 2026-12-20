//! Disappear: "{U}: Return enchanted creature and Disappear to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Disappear.DisappearEffect", apply)];

/// Returns this Aura and the creature it enchants to their owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = cx.source_id();
    let o = game.obj(aura);
    let attached = if o.zone == Zone::Battlefield { o.attached_to } else { o.lki_attached_to };
    let Some((enchanted, zcc)) = attached else { return Some(()) };
    if cx.source_on_battlefield(game) {
        game.move_to(aura, Zone::Hand);
    }
    if game.obj(enchanted).zone == Zone::Battlefield && game.obj(enchanted).zcc == zcc {
        game.move_to(enchanted, Zone::Hand);
    }
    Some(())
}
