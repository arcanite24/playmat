//! Ashiok, Wicked Manipulator: "If you would pay life while your library has at least that many cards in it, exile
//! that many cards from the top of your library instead." and "-7: Target player exiles the top X cards of their
//! library, where X is the total mana value of cards you own in exile."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "AshiokWickedManipulator.AshiokWickedManipulatorReplacementEffect",
        &[EventType::PayLife],
        applies,
        replace,
    ),
    Handler::value("TotalCardsExiledOwnedManaValue", exiled_owned_mana_value),
];

/// Applies when the controller would pay life and has at least that many cards in their library.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
        && ev.amount >= 0
        && game.player(cx.controller).library.len() >= ev.amount as usize
}

/// Exiles that many cards from the top of the controller's library instead of paying life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let n = ev.amount.max(0) as usize;
    let top: Vec<ObjId> = game.player(cx.controller).library.iter().take(n).copied().collect();
    for card in top {
        game.move_to(card, Zone::Exile);
    }
    true
}

/// `TotalCardsExiledOwnedManaValue`: total mana value of cards you own in exile.
fn exiled_owned_mana_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.exile
        .iter()
        .copied()
        .filter(|&id| game.obj(id).owner == you)
        .map(|id| game.obj(id).def.mana_value() as i32)
        .sum()
}
