//! Forbidden Crypt: "If you would draw a card, return a card from your graveyard to your hand instead. If you can't,
//! you lose the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ForbiddenCrypt.ForbiddenCryptDrawCardReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        game.player_mut(you).lost = true;
        return Some(true);
    }
    let chosen = choose_cards(game, d, you, &gy, &gy, 1, 1, "card from your graveyard to return to your hand")?;
    if let Some(&card) = chosen.first() {
        game.move_to(card, Zone::Hand);
    } else {
        game.player_mut(you).lost = true;
    }
    Some(true)
}
