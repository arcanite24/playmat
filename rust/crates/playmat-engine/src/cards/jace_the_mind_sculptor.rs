//! Jace, the Mind Sculptor: "+2: Look at the top card of target player's library. You may put that card on the bottom
//! of that player's library." and "-12: Exile all cards from target player's library, then that player shuffles their
//! hand into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JaceTheMindSculptor.JaceTheMindSculptorEffect1", apply_plus2),
    Handler::effect("JaceTheMindSculptor.JaceTheMindSculptorEffect2", apply_ult),
];

/// Shows the target player's top library card to the controller and optionally moves it to the bottom.
fn apply_plus2(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(player) = cx.player(0) else { return Some(()) };
    let Some(card) = game.player(player).library.first().copied() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: controller,
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: vec![card],
    });
    if choose_use(game, d, controller, "Put that card on the bottom of its owner's library?")? {
        to_library(game, card, false);
    } else if crate::log::kept(game) {
        crate::log::inform(
            game,
            format!("{} puts the card back on top of the library.", crate::log::player(controller)),
        );
    }
    Some(())
}

/// Exiles all cards from target player's library, then that player shuffles their hand into their library.
fn apply_ult(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let lib = game.player(player).library.clone();
    for card in lib {
        game.move_to(card, Zone::Exile);
    }
    let hand = game.player(player).hand.clone();
    for card in hand {
        to_library(game, card, true);
    }
    let mut new_lib = std::mem::take(&mut game.player_mut(player).library);
    game.rng.shuffle(&mut new_lib);
    game.player_mut(player).library = new_lib;
    Some(())
}
