//! Maintenance Droid: "{T}: Choose target card you own with a repair counter on it. You may remove a repair counter
//! from it or put another repair counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MaintenanceDroid.MaintenanceDroidEffect", apply)];

/// Asks whether to remove a repair counter or add another repair counter on the targeted graveyard card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let choices = vec!["Remove a repair counter".to_string(), "Add another repair counter".to_string()];
    let q = Query::Choice { message: "Choose mode".into(), choices };
    let chosen = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) if t == "Remove a repair counter" || t == "Add another repair counter" => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    if chosen == "Remove a repair counter" {
        if game.obj(card).counter("repair") > 0 {
            game.obj_mut(card).add_counters("repair", -1);
            if game.obj(card).counter("repair") == 0 {
                let fired = game.triggers([card], |_, _, _, t| matches!(t, Trigger::RepairLastCounter));
                game.pending.extend(fired);
            }
        }
    } else {
        game.obj_mut(card).add_counters("repair", 1);
    }
    Some(())
}
