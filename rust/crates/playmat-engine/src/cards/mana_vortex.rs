//! Mana Vortex: "When you cast this spell, counter it unless you sacrifice a land."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaVortex.CounterSourceEffect", apply)];

/// Offers to sacrifice a land to prevent countering the source spell on the stack.
/// Matches XMage Java: only counters when `chooseUse` returns true and paying the sacrifice cost fails.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let on_stack = game.stack.iter().any(|i| i.card == src && i.ability.is_none() && i.delayed.is_none());
    if !on_stack || game.obj(src).zone != Zone::Stack {
        return Some(());
    }
    let spell_name = game.obj(src).name().to_string();
    let prompt = format!("Sacrifice a land to not counter {spell_name}?");
    if choose_use(game, d, you, &prompt)? {
        let cost = CostDef::SacrificeTargetCost { filter: Filter::of(vec![Pred::Type { t: CardType::Land }]), amount: 1 };
        if pay_cost(game, d, you, src, &cost) {
            if log::kept(game) {
                log::inform(game, format!("{} sacrifices a land to not counter {}.", log::player(you), spell_name));
            }
            return Some(());
        }
        if d.stopped() {
            return None;
        }
        if game.obj(src).zone == Zone::Stack
            && game.stack.iter().any(|i| i.card == src && i.ability.is_none() && i.delayed.is_none())
            && !cant_be_countered(game, src)
        {
            note_countered(game, src, src, you);
            Arc::make_mut(&mut game.stack).retain(|i| i.card != src || i.ability.is_some() || i.delayed.is_some());
            game.move_to(src, Zone::Graveyard);
        }
    }
    Some(())
}
