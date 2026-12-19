//! Storm of Forms: "When you cast this spell, copy it for each kind of counter among permanents you control. You may
//! choose new targets for the copies."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("StormOfForms.StormOfFormsEffect", apply)];

/// Counts distinct counter kinds among permanents the controller controls, then copies the cast spell on the stack
/// that many times (allowing new targets for each copy).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let Some(original) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned()
    else {
        return Some(());
    };
    let amount = {
        let mut kinds: HashSet<&str> = HashSet::new();
        for &o in game.battlefield.iter() {
            let obj = game.obj(o);
            if obj.controller == you {
                for (name, count) in &obj.counters {
                    if *count > 0 {
                        kinds.insert(name.as_str());
                    }
                }
            }
        }
        kinds.len()
    };
    for _ in 0..amount {
        copy_spell_with(game, d, &original, you, true, false)?;
    }
    Some(())
}
