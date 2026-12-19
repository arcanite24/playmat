//! Essence Reliquary: "{T}: Return another target permanent you control and all Auras you control attached to it to
//! their owner's hand. Activate only during your turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EssenceReliquary.EssenceReliquaryTargetEffect", apply)];

/// Returns the targeted permanent and every Aura controlled by the ability's controller attached to it to their
/// owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let mut to_hand = vec![perm];
    to_hand.extend(
        game.attachments(perm)
            .filter(|&a| {
                game.obj(a).zone == Zone::Battlefield
                    && !game.obj(a).phased_out
                    && game.obj(a).controller == you
                    && game.has_subtype(a, "Aura")
            })
            .collect::<Vec<_>>(),
    );
    for c in to_hand {
        if game.obj(c).zone == Zone::Battlefield {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
