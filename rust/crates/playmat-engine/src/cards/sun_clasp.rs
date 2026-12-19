//! Sun Clasp: "Enchant creature. Enchanted creature gets +1/+3. {W}: Return enchanted creature to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SunClasp.SunClaspReturnEffect", apply)];

/// Returns the creature enchanted by Sun Clasp (using last known attachment if the Aura left the battlefield) to its
/// owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let o = game.obj(cx.source_id());
    if o.zcc != cx.source.1 && o.zone == Zone::Battlefield {
        return Some(());
    }
    let attached = if o.zone == Zone::Battlefield { o.attached_to } else { o.lki_attached_to };
    let Some((enchanted, zcc)) = attached else { return Some(()) };
    if game.obj(enchanted).zone == Zone::Battlefield && game.obj(enchanted).zcc == zcc {
        game.move_to(enchanted, Zone::Hand);
    }
    Some(())
}
