//! Override: "Counter target spell unless its controller pays {1} for each artifact you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OverrideCard.OverrideEffect", apply)];

/// Pays generic mana equal to artifacts you control directly (`PLAY_MANA`, no YesNo prompt), matching Java's
/// `cost.pay(...)`; counters the target spell if they fail to pay.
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
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Artifact)
        })
        .count();
    if amount == 0 {
        return Some(());
    }
    let cost = ManaCost::parse(&format!("{{{amount}}}")).ok()?;
    let paid = pay_mana(game, d, spell_ctrl, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        log::inform(game, "Override: cost wasn't payed - countering target spell.".into());
        if !cant_be_countered(game, spell) {
            note_countered(game, spell, cx.source_id(), you);
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
            game.move_to(spell, Zone::Graveyard);
        }
    }
    Some(())
}
