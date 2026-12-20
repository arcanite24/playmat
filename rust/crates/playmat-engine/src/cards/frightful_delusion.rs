//! Frightful Delusion: "Counter target spell unless its controller pays {1}. That player discards a card."
//! Matches XMage behavior: controller discards a card first, then may pay {1} to avoid the spell being countered.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FrightfulDelusion.FrightfulDelusionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let Some(controller) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map(|i| i.controller)
    else {
        return Some(());
    };
    discard(game, d, controller, 1);
    if d.stopped() {
        return None;
    }
    let Ok(cost) = crate::card::ManaCost::parse("{1}") else {
        return Some(());
    };
    let paid = pay_mana(game, d, controller, &cost);
    if d.stopped() {
        return None;
    }
    if !paid && game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
