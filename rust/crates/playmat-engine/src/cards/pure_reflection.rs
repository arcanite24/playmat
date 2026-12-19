//! Pure Reflection: "Whenever a player casts a creature spell, destroy all Reflections. Then that player creates an
//! X/X white Reflection creature token, where X is the mana value of that spell."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PureReflection.PureReflectionEffect", apply).tokens(&["ReflectionPureToken"])];

/// Destroys all Reflections, then has the casting player create an X/X white Reflection token where X is the spell's
/// mana value (reading the stack item or its LKI if it already left the stack).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield && !game.lookback.contains(&src) {
        return Some(());
    }
    let spell = cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| match t {
        Target::Obj(o) => Some(*o),
        Target::Player(_) => None,
    });
    let Some(spell) = spell else {
        return Some(());
    };
    let (spell_controller, mv) = if let Some(item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    {
        let cost = &game.obj(spell).def.cost;
        let mv = cost.mana_value() as i32 + item.x * cost.x as i32;
        (item.controller, mv)
    } else {
        let o = game.obj(spell);
        let def = o.lki_def.as_ref().unwrap_or(&o.def);
        (o.controller, def.mana_value() as i32)
    };
    let reflections: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_subtype(id, "Reflection"))
        .collect();
    for id in reflections {
        destroy(game, id);
    }
    let e = EffectDef::CreateXXTokenEffect { token: cx.tokens[0].clone(), amount: Amount::Fixed(mv) };
    cx.run_as(game, d, &[e], spell_controller);
    (!d.stopped()).then_some(())
}
