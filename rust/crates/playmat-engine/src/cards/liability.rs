//! Liability: "Whenever a nontoken permanent is put into a player's graveyard from the battlefield, that player loses
//! 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Liability.LiabilityEffect", apply)];

/// Looks up the dying permanent's last controller from the battlefield-exit watcher and makes that player lose 1 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    let controller = game
        .watch
        .left_battlefield
        .iter()
        .rev()
        .find(|seen| seen.id == died && seen.died)
        .map(|seen| seen.controller)
        .unwrap_or_else(|| game.obj(died).owner);
    lose_life_by(game, controller, 1, Some(cx.source_id()), false);
    Some(())
}
