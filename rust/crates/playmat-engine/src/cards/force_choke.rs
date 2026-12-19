//! Force Choke: "Counter target spell. Its controller may pay life equal to that spell's mana value to return it to
//! its owner's hand. Scry 2."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForceChoke.ForceChokeEffect", apply)];

/// Offers the target spell's controller the option to pay life equal to its mana value to return it to its owner's
/// hand; otherwise counters it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_ctrl = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell)
        .map(|i| i.controller)
        .unwrap_or_else(|| game.obj(spell).controller);
    let mv = game.obj(spell).def.mana_value() as i32;
    let cost = CostDef::PayLifeCost { amount: mv };
    let paid = can_pay_cost(game, spell_ctrl, cx.source_id(), &cost)
        && choose_use(game, d, spell_ctrl, &format!("Pay {mv} life?"))?
        && pay_cost(game, d, spell_ctrl, cx.source_id(), &cost);
    if d.stopped() {
        return None;
    }
    if paid {
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        if game.obj(spell).zone == Zone::Stack {
            game.move_to(spell, Zone::Hand);
        }
    } else if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        if game.obj(spell).zone == Zone::Stack {
            game.move_to(spell, Zone::Graveyard);
        }
    }
    Some(())
}
