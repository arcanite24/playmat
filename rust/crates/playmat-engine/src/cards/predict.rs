//! Predict: "Choose a card name, then target player mills a card. If a card with the chosen name was milled this way,
//! you draw two cards. Otherwise, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Predict.PredictEffect", apply)];

/// Target player mills a card; draws two cards if it has the chosen name, otherwise draws one card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let card_name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(card_name) = card_name.filter(|n| !n.is_empty()) else { return Some(()) };
    let mut to_draw = 1usize;
    if let Some(top) = game.player(target_player).library.first().copied() {
        let same_name = game.obj(top).def.name.eq_ignore_ascii_case(&card_name)
            || game.obj(top).name().eq_ignore_ascii_case(&card_name);
        note(game, EventKind::Milled, Some(target_player), None, None, 1);
        game.move_to(top, Zone::Graveyard);
        if game.obj(top).zone == Zone::Graveyard && same_name {
            to_draw = 2;
        }
    }
    draw(game, controller, to_draw);
    Some(())
}
