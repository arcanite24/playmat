//! Galadriel's Dismissal: "each creature target player controls phases out."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GaladrielsDismissal.GaladrielsDismissalPhaseOutTargetPlayerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == player && game.has_type(*o, CardType::Creature))
        .collect();
    for c in creatures {
        phase_out(game, c);
    }
    Some(())
}
