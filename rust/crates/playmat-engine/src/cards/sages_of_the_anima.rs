//! Sages of the Anima: "If you would draw a card, instead reveal the top three cards of your library. Put all
//! creature cards revealed this way into your hand and the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "SagesOfTheAnima.SagesOfTheAnimaReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let player = ev.player;
    let top: Vec<ObjId> = game.player(player).library.iter().take(3).copied().collect();
    if top.is_empty() {
        return Some(true);
    }
    game.revealed.push(crate::state::Revealed {
        source: cx.source,
        zcc: game.obj(cx.source).zcc,
        paren: false,
        cards: top.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    let mut rest = Vec::new();
    for card in top {
        if game.has_type(card, CardType::Creature) {
            game.move_to(card, Zone::Hand);
        } else {
            rest.push(card);
        }
    }
    if !rest.is_empty() && !put_on_library(game, d, player, &rest, false, true) {
        return None;
    }
    Some(true)
}
