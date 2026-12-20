//! Evolutionary Escalation: "At the beginning of your upkeep, put three +1/+1 counters on target creature you control
//! and three +1/+1 counters on target creature an opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EvolutionaryEscalation.EvolutionaryEscalationEffect", apply)];

/// Puts three +1/+1 counters on each legal target across both target groups.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for i in 0..cx.legal.len() {
        for o in cx.objs(i) {
            if game.obj(o).zone == Zone::Battlefield {
                put_counters(game, o, "+1/+1", 3, you);
            }
        }
    }
    Some(())
}
