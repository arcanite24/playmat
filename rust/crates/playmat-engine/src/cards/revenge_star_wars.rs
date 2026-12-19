//! Revenge (Star Wars): "Target creature you control gets +4/+0 until end of turn before it fights if you lost life
//! this turn. Target creature you control fights target creature an opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RevengeStarWars.RevengeEffect", apply)];

/// Gives the first targeted creature +4/+0 until end of turn if it is still a creature on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield && game.has_type(target, CardType::Creature) {
        boost(game, target, 4, 0, Duration::EndOfTurn);
    }
    Some(())
}
