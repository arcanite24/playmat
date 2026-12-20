//! Reverse the Polarity: "Choose one: Counter all other spells. Switch each creature's power and toughness until end
//! of turn. Creatures can't be blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReverseThePolarity.ReverseThePolarityCounterAllEffect", apply)];

/// Counters every other spell currently on the stack (iterating top to bottom, matching XMage's stack order).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let spells: Vec<ObjId> = game
        .stack
        .iter()
        .rev()
        .filter(|i| i.ability.is_none() && i.delayed.is_none() && i.card != src)
        .map(|i| i.card)
        .collect();
    for spell in spells {
        cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(spell)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
