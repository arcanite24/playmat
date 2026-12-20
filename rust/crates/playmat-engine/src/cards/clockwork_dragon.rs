//! Clockwork Dragon: "Flying. Clockwork Dragon enters the battlefield with six +1/+1 counters on it. Whenever
//! Clockwork Dragon attacks or blocks, remove a +1/+1 counter from it at end of combat. {3}: Put a +1/+1 counter
//! on Clockwork Dragon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClockworkDragon.ClockworkDragonEffect", apply)];

/// Schedules an end-of-combat delayed trigger to remove a +1/+1 counter from this permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let delayed = Delayed {
        rule: "At end of combat, remove a +1/+1 counter from {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::RemoveCounterSourceEffect {
            counter: crate::card::CounterDef { name: "+1/+1".into(), amount: 1 },
        }],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}
