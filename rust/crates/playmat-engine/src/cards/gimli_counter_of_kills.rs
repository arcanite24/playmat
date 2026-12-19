//! Gimli, Counter of Kills: "Whenever a creature an opponent controls dies, Gimli, Counter of Kills deals 1 damage to
//! that creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GimliCounterOfKills.GimliCounterOfKillsEffect", apply)];

/// Deals 1 damage to the controller of the creature that died.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, died_ctrl)) = cx.item.died else {
        return Some(());
    };
    deal_damage(game, cx.source_id(), Target::Player(died_ctrl), 1, false);
    Some(())
}
