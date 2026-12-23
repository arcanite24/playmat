//! Falkenrath Torturer: "Sacrifice a creature: Falkenrath Torturer gains flying until end of turn. If the sacrificed
//! creature was a Human, put a +1/+1 counter on Falkenrath Torturer."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FalkenrathTorturer.FalkenrathAristocratEffect", apply),
    Handler::effect("FalkenrathTorturer.FalkenrathTorturerEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sacrificed) = cx.item.sacrificed.first() else { return Some(()) };
    let human = game.has_subtype(sacrificed, "Human");
    let me = cx.source_id();
    if human && game.obj(me).zone == Zone::Battlefield {
        add_counters_by(game, me, "+1/+1", 1, Some(cx.controller()));
    }
    Some(())
}
