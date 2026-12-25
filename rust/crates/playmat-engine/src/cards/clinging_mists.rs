//! Clinging Mists: "Prevent all combat damage that would be dealt this turn.
//! Fateful hour -- If you have 5 or less life, tap all attacking creatures. Those creatures don't untap during their
//! controller's next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClingingMists.ClingingMistsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let attacking: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature) && game.obj(id).attacking.is_some())
        .collect();
    if attacking.is_empty() {
        return Some(());
    }
    for &id in &attacking {
        tap(game, id);
    }
    let targets: Vec<Target> = attacking.into_iter().map(Target::Obj).collect();
    cx.run_on(game, d, &[EffectDef::DontUntapInControllersNextUntapStepTargetEffect], targets);
    Some(())
}
