//! Doomsday: "Search your library and graveyard for five cards and exile the rest. Put the chosen cards on top of your
//! library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Doomsday.DoomsdayEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut all = game.player(controller).library.clone();
    all.extend(game.player(controller).graveyard.iter().copied());
    let number = all.len().min(5);
    let chosen = choose_cards(game, d, controller, &all, &all, number, number, "")?;
    for c in &all {
        if !chosen.contains(c) {
            game.move_to(*c, Zone::Exile);
        }
    }
    if !put_on_library(game, d, controller, &chosen, true, true) {
        return None;
    }
    Some(())
}
