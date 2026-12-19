//! Mise: "Choose a nonland card name, then reveal the top card of your library. If that card has the chosen name, you
//! draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mise.MiseEffect", apply)];

/// Reveals the top card of the controller's library and draws three cards if its name matches the name chosen by
/// `ChooseACardNameEffect`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone() else {
        return Some(());
    };
    let Some(&top) = game.player(you).library.first() else {
        return Some(());
    };
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    if game.obj(top).def.name == name {
        draw(game, you, 3);
    }
    Some(())
}
