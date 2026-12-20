//! Legion Leadership: "Until end of turn, double target creature's power and it gains first strike."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LegionLeadership.LegionLeadershipTargetEffect", apply)];

/// Boosts the targeted creature's power by its current power until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    boost(game, target, power, 0, Duration::EndOfTurn);
    Some(())
}
