//! Grip of Amnesia: "Counter target spell unless its controller exiles all cards from their graveyard. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GripOfAmnesia.GripOfAmnesiaEffect", apply)];

/// Offers the targeted spell's controller the choice to exile all cards from their graveyard; otherwise counters it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Stack) else {
        return Some(());
    };
    let spell_controller = game.obj(spell).controller;
    let message = format!(
        "Exile all cards from your graveyard? (Otherwise {} will be countered)",
        log::object(game, spell)
    );
    if choose_use(game, d, spell_controller, &message)? {
        let gy: Vec<ObjId> = game.player(spell_controller).graveyard.clone();
        for c in gy {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    } else if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack)
            .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
