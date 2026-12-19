//! Coral Fighters: "Whenever this creature attacks and isn't blocked, look at the top card of defending player's
//! library. You may put that card on the bottom of that player's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoralFighters.CoralFightersEffect", apply)];

/// Lets the controller look at the top card of defending player's library and optionally put it on the bottom.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defending) = cx.player(0) else {
        return Some(());
    };
    let Some(&card) = game.player(defending).library.first() else {
        return Some(());
    };
    let you = cx.controller();
    game.set_card_prompt("Coral Fighters", &[card]);
    let put_bottom = choose_use(game, d, you, "Put that card on the bottom of its owner's library?");
    game.card_prompt = None;
    if put_bottom? {
        to_library(game, card, false);
    } else if log::kept(game) {
        log::inform(game, format!("{} puts the card back on top of the library.", log::player(you)));
    }
    Some(())
}
