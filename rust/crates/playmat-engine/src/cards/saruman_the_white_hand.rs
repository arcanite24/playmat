//! Saruman, the White Hand: "Whenever you cast a noncreature spell, amass Orcs X, where X is that spell's mana value.
//! Goblins and Orcs you control have ward {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SarumanTheWhiteHand.SarumanTheWhiteHandEffect", apply)
    .effects(&["new AmassEffect(1, SubType.ORC)"])];

/// Amasses Orcs equal to the mana value of the spell that triggered this ability (using LKI if it left the stack).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell_id = cx
        .item
        .cast_spell
        .or_else(|| cx.item.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(spell) = spell_id else {
        return Some(());
    };
    let on_stack =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    let mv = if let Some(si) = on_stack {
        let c = &game.obj(spell).def.cost;
        c.mana_value() as i32 + si.x * c.x as i32
    } else if cx.item.x > 0 {
        cx.item.x
    } else {
        let o = game.obj(spell);
        o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
    };
    super::widespread_brutality::amass(game, d, cx, mv)?;
    Some(())
}
