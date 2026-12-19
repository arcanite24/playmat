//! Clockwork Beetle: "Clockwork Beetle enters the battlefield with two +1/+1 counters on it. Whenever Clockwork
//! Beetle attacks or blocks, remove a +1/+1 counter from it at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClockworkBeetle.ClockworkBeetleEffect", apply)];

/// Schedules an end-of-combat delayed trigger to remove a +1/+1 counter from this permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let delayed = Delayed {
        rule: "At end of combat, remove a +1/+1 counter from that creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::RemoveCounterTargetEffect { counter: "+1/+1".into() }],
        source_zcc: zcc,
        fixed: vec![(src, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}
