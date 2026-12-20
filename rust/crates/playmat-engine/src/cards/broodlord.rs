//! Broodlord: "Brood Telepathy - When Broodlord enters the battlefield, distribute X +1/+1 counters among any number
//! of other target creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Broodlord.BroodlordEffect", apply)];

/// Distributes the chosen amounts of +1/+1 counters among the still-legal target creatures.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let chosen = cx.item.targets.first().cloned().unwrap_or_default();
    let ok = cx.legal.first().cloned().unwrap_or_default();
    let controller = cx.controller();
    for (t, n) in chosen.iter().zip(cx.item.target_amounts.iter()) {
        if *n < 1 {
            continue;
        }
        if let Target::Obj(o) = t {
            if ok.contains(t) && game.obj(*o).zone == Zone::Battlefield {
                add_counters_by(game, *o, "+1/+1", *n, Some(controller));
            }
        }
    }
    Some(())
}
