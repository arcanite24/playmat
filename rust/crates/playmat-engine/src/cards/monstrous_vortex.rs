//! Monstrous Vortex: "Whenever you cast a creature spell with power 5 or greater, discover X, where X is that spell's
//! mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MonstrousVortex.MonstrousVortexEffect", apply)];

/// Discovers X, where X is the mana value of the triggering spell (on the stack or its last known information).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell_id = cx.item.cast_spell.or_else(|| {
        cx.item.targets.iter().flatten().find_map(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(spell) = spell_id else { return Some(()) };
    let on_stack = game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    let mv = if let Some(si) = on_stack {
        let c = &game.obj(spell).def.cost;
        c.mana_value() as i32 + si.x * c.x as i32
    } else if cx.item.x > 0 {
        cx.item.x
    } else {
        let o = game.obj(spell);
        o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
    };
    if !discover(game, d, cx.controller(), mv) {
        return None;
    }
    Some(())
}
