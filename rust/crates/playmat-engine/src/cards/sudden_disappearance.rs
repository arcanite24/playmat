//! Sudden Disappearance: "Exile all nonland permanents target player controls. Return the exiled cards to the
//! battlefield under their owner's control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuddenDisappearance.SuddenDisappearanceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let targets: Vec<Target> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == p && !game.has_type(*id, CardType::Land))
        .map(Target::Obj)
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let e = EffectDef::ExileReturnBattlefieldNextEndStepTargetEffect {
        your_control: false,
        tapped: false,
        counters: None,
    };
    cx.run_on(game, d, &[e], targets);
    if d.stopped() {
        return None;
    }
    Some(())
}
