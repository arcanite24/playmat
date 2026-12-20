//! Beacon of Tomorrows: "Target player takes an extra turn after this one. Shuffle Beacon of Tomorrows into its
//! owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BeaconOfTomorrows.BeaconOfTomorrowsEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    if !game.player(target).lost {
        game.extra_turns.push(target);
    }
    Some(())
}
