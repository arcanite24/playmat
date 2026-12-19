//! Strength of the Tajuru: "Choose target creature, then choose another target creature for each time this spell was
//! kicked. Put X +1/+1 counters on each of them."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("StrengthOfTheTajuru.StrengthOfTheTajuruAddCountersTargetEffect", apply)];

/// Puts X +1/+1 counters on each targeted creature still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let by = Some(cx.controller());
    for ts in cx.legal {
        for t in ts {
            if let Target::Obj(id) = *t {
                if game.obj(id).zone == Zone::Battlefield {
                    add_counters_by(game, id, "+1/+1", amount, by);
                }
            }
        }
    }
    Some(())
}
