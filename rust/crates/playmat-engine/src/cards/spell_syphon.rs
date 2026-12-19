//! Spell Syphon: "Counter target spell unless its controller pays {1} for each blue permanent you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpellSyphon.SpellSyphonEffect", apply)];

/// Counts blue permanents you control; if at least one, asks the targeted spell's controller to pay that much
/// generic mana directly, countering the spell if they fail to pay.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_ctrl = game.obj(spell).controller;
    let amount = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.colors(p).contains(&Color::U))
        .count();
    if amount == 0 {
        log::inform(game, "Spell Syphon: no blue permanents in controller's battlefield.".into());
        return Some(());
    }
    let cost = ManaCost::parse(&format!("{{{amount}}}")).ok()?;
    let paid = pay_mana(game, d, spell_ctrl, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        log::inform(game, "Spell Syphon: cost wasn't payed - countering target spell.".into());
        if !cant_be_countered(game, spell) {
            note_countered(game, spell, cx.source_id(), you);
            Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
            game.move_to(spell, Zone::Graveyard);
        }
    }
    Some(())
}
