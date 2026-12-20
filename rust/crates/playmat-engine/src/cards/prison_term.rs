//! Prison Term: "Whenever a creature enters under an opponent's control, you may attach Prison Term to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrisonTerm.PrisonTermEffect", apply)];

/// Moves this Aura from its currently enchanted permanent to the entering opponent's creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(old) = game.attached(src) else {
        return Some(());
    };
    if game.obj(old).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    game.attach_to(src, target, zcc);
    Some(())
}
