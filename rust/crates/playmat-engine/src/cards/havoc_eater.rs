//! Havoc Eater: "When Havoc Eater enters, for each opponent, goad up to one target creature that opponent controls.
//! Put X +1/+1 counters on Havoc Eater, where X is the total power of creatures goaded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HavocEater.HavocEaterEffect", apply)];

/// Puts +1/+1 counters on Havoc Eater equal to the total power of the targeted creatures still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mut amount = 0;
    for group in cx.legal {
        for t in group {
            if let Target::Obj(id) = t {
                if game.obj(*id).zone == Zone::Battlefield {
                    amount += game.power_toughness(*id).0;
                }
            }
        }
    }
    if amount > 0 {
        put_counters(game, cx.source_id(), "+1/+1", amount, cx.controller());
    }
    Some(())
}
