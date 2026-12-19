//! Enduring Renewal: "Play with your hand revealed. If you would draw a card, reveal the top card of your library
//! instead. If it's a creature card, put it into your graveyard. Otherwise, draw a card. Whenever a creature is put
//! into your graveyard from the battlefield, return it to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EnduringRenewal.EnduringRenewalReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// Applies whenever this enchantment's controller would draw a card.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Reveals the top card of your library: puts it into your graveyard if it's a creature card, else draws it.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let you = ev.player;
    let Some(&card) = game.player(you).library.first() else {
        return false;
    };
    let zcc = game.obj(cx.source).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Creature) {
        game.move_to(card, Zone::Graveyard);
    } else {
        draw_applied(game, you, 1, &ev.applied);
    }
    true
}
