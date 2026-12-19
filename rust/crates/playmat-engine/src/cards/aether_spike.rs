//! Aether Spike: "Choose target spell. You get {E}{E}, then you may pay any amount of {E}. Counter that spell unless
//! its controller pays {1} for each {E} paid this way."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("AetherSpike.AetherSpikeEffect", apply)];

/// Pays 0..=energy (skipped when the controller has no energy), then counters target spell unless its controller pays
/// {1} for each energy paid
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max = energy(game, you);
    let to_pay = if max <= 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max }) {
                Answer::Int(n) if (0..=max).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let paid = if to_pay > 0 {
        add_energy(game, you, -to_pay);
        to_pay
    } else {
        0
    };
    let effect = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(Amount::Fixed(paid)),
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run(game, d, &[effect]);
    (!d.stopped()).then_some(())
}
