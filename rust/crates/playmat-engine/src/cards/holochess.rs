//! Holochess: "Choose a number between 0 and 3. If the chosen number is less than the number of creatures an opponent
//! controls, draw X cards where X is the chosen number. Otherwise, counter target spell unless its controller pays
//! {X}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Holochess.HolochessEffect", apply)];

/// Picks 0..=3; draws that many if strictly fewer than the target opponent's creatures, else counters a chosen spell
/// unless its controller pays that much generic mana.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let chosen_number = loop {
        match ask(game, d, controller, &Query::Amount { min: 0, max: 3 }) {
            Answer::Int(n) if (0..=3).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let creatures = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == opp && game.has_type(o, crate::card::CardType::Creature))
        .count();
    if (chosen_number as usize) < creatures {
        draw(game, controller, chosen_number as usize);
        return Some(());
    }
    if game.stack.is_empty() {
        return Some(());
    }
    let target_def = crate::card::TargetDef::TargetSpell { filter: Filter::default(), min: 1, max: 1 };
    let rule = item_rule(game, cx.item);
    let Some(picked) = choose_target(game, d, controller, &target_def, Some(cx.source_id()), &rule, false) else {
        return if d.stopped() { None } else { Some(()) };
    };
    let Some(Target::Obj(spell)) = picked.first().copied() else { return Some(()) };
    let Some(payer) = game.stack.iter().find(|i| i.card == spell && i.ability.is_none()).map(|i| i.controller) else {
        return Some(());
    };
    let cost = vec![crate::card::CostDef::ManaCost { cost: format!("{{{chosen_number}}}") }];
    let reason = format!("to prevent countering {}", game.obj(spell).name());
    let paid = pay_unless(game, d, payer, spell, &cost, Some(&reason))?;
    if !paid && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), controller);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
