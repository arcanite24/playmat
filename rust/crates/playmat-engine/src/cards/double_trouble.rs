//! Double Trouble: "Double the power of each creature you control until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoubleTrouble.DoubleTroubleEffect", apply)];

/// Gives each creature you control +X/+0 until end of turn, where X is its current power (if nonzero).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    for p in creatures {
        let power = game.power_toughness(p).0;
        if power != 0 {
            boost(game, p, power, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
