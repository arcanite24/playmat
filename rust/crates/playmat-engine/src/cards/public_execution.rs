//! Public Execution: "Destroy target creature an opponent controls. Each other creature that player controls gets
//! -2/-0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PublicExecution.PublicExecutionEffect", apply)];

/// Gives -2/-0 until end of turn to each other creature controlled by the targeted creature's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| match t {
        Target::Obj(o) => Some(*o),
        Target::Player(_) => None,
    });
    let Some(target) = target else {
        return Some(());
    };
    let opponent = game.obj(target).controller;
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if id != target
            && !game.obj(id).phased_out
            && game.obj(id).controller == opponent
            && game.has_type(id, CardType::Creature)
        {
            boost(game, id, -2, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
