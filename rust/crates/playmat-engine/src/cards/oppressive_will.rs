//! Oppressive Will: "Counter target spell unless its controller pays {1} for each card in your hand."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("OppressiveWill.SpellSyphonEffect", apply)];

/// Counters the targeted spell unless its controller pays {1} for each card in your hand (calling `pay_mana` directly
/// to match XMage's `cost.pay(...)` without a separate `chooseUse` prompt).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(spell_ctrl) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none()).map(|i| i.controller)
    else {
        return Some(());
    };
    let amount = game.player(you).hand.len() as u32;
    if amount > 0 {
        let cost = ManaCost { generic: amount, text: format!("{{{amount}}}"), ..Default::default() };
        let paid = pay_mana(game, d, spell_ctrl, &cost);
        if d.stopped() {
            return None;
        }
        if !paid && game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
            if log::kept(game) {
                log::inform(
                    game,
                    format!("{}: cost wasn't payed - countering target spell.", log::object(game, cx.source_id())),
                );
            }
            note_countered(game, spell, cx.source_id(), you);
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
            game.move_to(spell, Zone::Graveyard);
        }
    }
    Some(())
}
