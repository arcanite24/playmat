//! Mirrorform: "Each nonland permanent you control becomes a copy of target non-Aura permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mirrorform.MirrorformEffect", apply)];

/// `game.copyPermanent(targetPermanent, permanent.getId(), source, new EmptyCopyApplier())` for each nonland permanent
/// you control (permanent duration).
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let copy = Arc::new((*game.obj(of).copiable()).clone());
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == you && !game.has_type(*o, CardType::Land))
        .collect();
    for to in targets {
        let o = game.obj_mut(to);
        if o.printed_def.is_none() {
            o.printed_def = Some(o.def.clone());
        }
        o.copied_def = Some(copy.clone());
        o.def = copy.clone();
    }
    Some(())
}
