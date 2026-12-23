//! Unbound Flourishing: "Whenever you cast a permanent spell with a mana cost that contains {X}, double the value of X."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UnboundFlourishing.UnboundFlourishingDoubleXEffect", apply),
    Handler::predicate("UnboundFlourishing.UnboundFlourishingCostContainsXPredicate", cost_contains_x),
];

/// Doubles the value of X on the triggered permanent spell if it is still on the stack.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(spell_id)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let mut doubled = None;
    if let Some(item) = Arc::make_mut(&mut game.stack)
        .iter_mut()
        .rev()
        .find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
    {
        let next_x = item.x.saturating_mul(2);
        item.x = next_x;
        doubled = Some(next_x);
    }
    if let Some(next_x) = doubled {
        game.obj_mut(spell_id).cast_x = next_x;
    }
    Some(())
}

fn cost_contains_x(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).def.cost.x > 0
}
