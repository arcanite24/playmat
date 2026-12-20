//! Change of Plans: "Each of X target creatures you control connive. You may have any number of them phase out."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChangeOfPlans.ChangeOfPlansEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let possible: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&id| game.obj(id).zone == Zone::Battlefield && !game.obj(id).phased_out)
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    game.set_card_prompt("Choose any number of those creatures to phase out", &possible);
    let chosen = choose_cards(game, d, cx.controller(), &possible, &possible, 0, possible.len(), "");
    game.card_prompt = None;
    for id in chosen? {
        if game.obj(id).zone == Zone::Battlefield {
            phase_out(game, id);
        }
    }
    Some(())
}
