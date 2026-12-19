//! Fulfill Contract: "Destroy target creature with a bounty counter on it. If that creature is destroyed
//! this way, you may put a +1/+1 counter on target Rogue or Hunter you control."
//! Matches XMage behavior: puts the +1/+1 counter without a separate chooseUse prompt.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FulfillContract.FulfillContractEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to_destroy) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(to_destroy).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(to_destroy).zcc;
    destroy_with(game, to_destroy, true);
    if game.obj(to_destroy).zone != Zone::Battlefield || game.obj(to_destroy).zcc != zcc {
        if let Some(to_counter) = cx.obj(1) {
            if game.obj(to_counter).zone == Zone::Battlefield {
                add_counters_by(game, to_counter, "+1/+1", 1, Some(cx.controller()));
            }
        }
    }
    Some(())
}
