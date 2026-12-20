//! Word of Undoing: "Return target creature and all white Auras you own attached to it to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WordOfUndoing.WordOfUndoingReturnToHandEffect", apply)];

/// Returns target creature and all white Auras attached to it controlled by the spell's controller (matching
/// XMage Java) to their owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
    let mut to_return: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&a| {
            game.obj(a).attached_to.is_some_and(|(to, zcc)| to == target && zcc == target_zcc)
                && game.obj(a).controller == you
                && game.has_subtype(a, "Aura")
                && game.colors(a).contains(&Color::W)
        })
        .collect();
    to_return.push(target);
    for id in to_return {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}
