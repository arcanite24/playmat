//! Spinal Embrace: "Cast this spell only during combat. Untap target creature you don't control and gain control of
//! it. It gains haste until end of turn. At the beginning of the next end step, sacrifice it. If you do, you gain
//! life equal to its toughness."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SpinalEmbrace.SpinalEmbraceAddDelayedEffect", add_delayed),
    Handler::effect("SpinalEmbrace.SpinalEmbraceSacrificeEffect", sacrifice_and_gain),
];

/// Registers the next-end-step delayed trigger that sacrifices the targeted creature and gains life.
fn add_delayed(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
        if let Target::Obj(o) = t {
            Some(*o)
        } else {
            None
        }
    }) else {
        return Some(());
    };
    let handler = serde_json::from_value(serde_json::json!("SpinalEmbrace.SpinalEmbraceSacrificeEffect")).ok()?;
    let effect = EffectDef::CardEffect {
        handler,
        args: Vec::new(),
        tokens: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
    };
    let zcc = game.obj(target).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice it. If you do, you gain life equal to its toughness."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(target, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Sacrifices the fixed target permanent and gains life. Note: XMage's SpinalEmbrace.java line 111 calls
/// `permanent.getPower().getValue()` even though the card text says toughness; this matches XMage Java directly.
fn sacrifice_and_gain(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for p in cx.objs(0) {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let amount = game.power_toughness(p).0;
        sacrifice(game, p);
        gain_life(game, you, amount);
    }
    Some(())
}
