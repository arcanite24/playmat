//! Split Decision: "Will of the council - Choose target instant or sorcery spell. Starting with you, each player votes
//! for denial or duplication. If denial gets more votes, counter the spell. If duplication gets more votes or the vote
//! is tied, copy the spell. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SplitDecision.SplitDecisionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let name = log::object(game, spell);
    let prompt = format!("Denial (counter {name})?");
    let seats = game.seats();
    let mut denial = 0u32;
    let mut duplication = 0u32;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, p, &prompt)? {
            denial += 1;
        } else {
            duplication += 1;
        }
    }
    if denial > duplication {
        if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
            note_countered(game, spell, cx.source_id(), you);
            Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
            game.move_to(spell, Zone::Graveyard);
        }
    } else {
        copy_spell(game, d, &original, you);
    }
    if d.stopped() { None } else { Some(()) }
}
