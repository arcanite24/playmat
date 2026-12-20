//! Hisoka, Minamo Sensei: "{2}{U}, Discard a card: Counter target spell if it has the same mana value as the discarded
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HisokaMinamoSensei.HisokaMinamoSenseiCounterEffect", apply)];

/// Counters the targeted spell if any card discarded to pay the activation cost has the same mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_mv = game.obj(spell).def.mana_value();
    let matched = cx.item.cost_discarded.iter().any(|c| game.obj(*c).def.mana_value() == spell_mv);
    if matched && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
