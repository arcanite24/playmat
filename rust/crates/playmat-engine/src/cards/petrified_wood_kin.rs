//! Petrified Wood-Kin: "Bloodthirst X (This creature enters the battlefield with X +1/+1 counters on it, where X is
//! the damage dealt to your opponents this turn.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PetrifiedWoodKin.PetrifiedWoodKinEffect", apply)];

/// Enters with +1/+1 counters equal to the total damage dealt to opponents this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opponents = game.opponents_of(you);
    let amount: i32 = game
        .watch
        .damage
        .iter()
        .filter(|dmg| matches!(dmg.to, Target::Player(p) if opponents.contains(&p)))
        .map(|dmg| dmg.amount)
        .sum();
    if amount > 0 {
        add_entering_counters_by(game, cx.source_id(), "+1/+1", amount, Some(you));
    }
    Some(())
}
