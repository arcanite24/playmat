//! Persistent Constrictor: "At the beginning of each opponent's upkeep, they lose 1 life and you put a -1/-1 counter on
//! up to one target creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PersistentConstrictor.PersistentConstrictorEffect", apply)];

/// The active player (the opponent whose upkeep just began) loses 1 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    lose_life(game, player, 1);
    Some(())
}
