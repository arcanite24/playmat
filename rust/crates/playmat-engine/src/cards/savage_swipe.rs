//! Savage Swipe: "Target creature you control gets +2/+2 until end of turn if its power is 2. Then it fights target
//! creature you don't control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SavageSwipe.SavageSwipeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(a) = cx.obj(0) else { return Some(()) };
    if game.power_toughness(a).0 == 2 {
        boost(game, a, 2, 2, Duration::EndOfTurn);
    }
    cx.run(game, d, &[EffectDef::FightTargetsEffect]);
    Some(())
}
