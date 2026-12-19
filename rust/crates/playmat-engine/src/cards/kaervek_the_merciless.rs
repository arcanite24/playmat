//! Kaervek the Merciless: "Whenever an opponent casts a spell, Kaervek the Merciless deals damage to any target equal
//! to that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KaervekTheMerciless.KaervekTheMercilessEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx
        .target(0)
        .filter(|t| match t {
            Target::Player(_) => true,
            Target::Obj(o) => game.obj(*o).zone == Zone::Battlefield,
        })
        .or_else(|| cx.target(1));
    let Some(target) = target else { return Some(()) };
    let spell_id = cx
        .item
        .cast_spell
        .or_else(|| match cx.item.targets.first().and_then(|ts| ts.first()) {
            Some(Target::Obj(o)) => Some(*o),
            _ => None,
        });
    let cost = if let Some(spell) = spell_id {
        let on_stack =
            game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
        if let Some(si) = on_stack {
            let c = &game.obj(spell).def.cost;
            c.mana_value() as i32 + si.x * c.x as i32
        } else if cx.item.x > 0 {
            cx.item.x
        } else {
            let o = game.obj(spell);
            o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
        }
    } else {
        cx.item.x
    };
    if cost > 0 {
        deal_damage(game, cx.source_id(), target, cost, false);
    }
    Some(())
}
