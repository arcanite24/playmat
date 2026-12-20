//! Miles Morales // Ultimate Spider-Man:
//! Back face Camouflage: "{2}: Put a +1/+1 counter on Ultimate Spider-Man. He gains hexproof and becomes colorless
//! until end of turn."
//! Back face attack trigger: "Whenever you attack, double the number of each kind of counter on each Spider and
//! legendary creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MilesMorales.BecomesColorSourceEffect", becomes_colorless)
        .args(&["one_of:ObjectColor.COLORLESS", "one_of:Duration.EndOfTurn"]),
    Handler::effect("MilesMorales.DoubleCounterOnEachPermanentEffect", double_counters)
        .args(&["one_of:null", "filter"]),
];

/// `BecomesColorSourceEffect(ObjectColor.COLORLESS, Duration.EndOfTurn)`: overrides the source's colors to empty
/// (colorless) until end of turn while it remains the same permanent on the battlefield.
fn becomes_colorless(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        game.color_overrides.push((cx.source_id(), cx.source.1, Vec::new(), false, true));
    }
    Some(())
}

/// `DoubleCounterOnEachPermanentEffect(null, filter)`: doubles the count of each kind of counter on every permanent
/// matching `cx.filters[0]`.
fn double_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.filter_matches(filter, you, Some(src), *id))
        .collect();
    for id in targets {
        let counters = game.obj(id).counters.clone();
        for (name, count) in counters {
            if count > 0 {
                put_counters(game, id, &name, count, you);
            }
        }
    }
    Some(())
}
