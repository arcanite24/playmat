//! Abundance: "If you would draw a card, you may instead choose land or nonland and reveal cards from the top of
//! your library until you reveal a card of the chosen kind. Put that card into your hand and put all other cards
//! revealed this way on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "Abundance.AbundanceReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let you = ev.player;
    if !choose_use(game, d, you, "Use Abundance replacement effect instead of drawing?")? {
        return Some(false);
    }
    let want_land = choose_use(game, d, you, "Choose land? (No chooses nonland)")?;
    if log::kept(game) {
        let choice = if want_land { "land" } else { "nonland" };
        log::inform(game, format!("{} chooses {choice}.", log::player(you)));
    }
    let lib = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut found = None;
    for &card in lib.iter() {
        revealed.push(card);
        let is_land = game.obj(card).def.is(CardType::Land);
        if is_land == want_land {
            found = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source,
            zcc,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    if let Some(card) = found {
        game.move_to(card, Zone::Hand);
        revealed.retain(|&c| c != card);
    }
    if !put_on_library(game, d, you, &revealed, false, true) {
        return None;
    }
    Some(true)
}
