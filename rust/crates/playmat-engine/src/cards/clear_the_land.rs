//! Clear the Land: "Each player reveals the top five cards of their library, puts all land cards revealed this way
//! onto the battlefield tapped, and exiles the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClearTheLand.ClearTheLandEffect", apply)];

/// In turn order starting with the controller, each player reveals their top five cards, puts the lands onto the
/// battlefield tapped, and exiles the rest.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut seats = Vec::new();
    let mut cur = cx.controller();
    for _ in 0..game.seats() {
        if !game.player(cur).lost && !seats.contains(&cur) {
            seats.push(cur);
        }
        cur = game.next_living_seat(cur);
    }
    for seat in seats {
        let top: Vec<ObjId> = game.player(seat).library.iter().take(5).copied().collect();
        if top.is_empty() {
            continue;
        }
        let shown: Vec<(ObjId, Zone)> = top.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: shown,
        });
        let mut lands = Vec::new();
        let mut rest = Vec::new();
        for c in top {
            if game.has_type(c, CardType::Land) {
                lands.push(c);
            } else {
                rest.push(c);
            }
        }
        if !put_cards(game, d, seat, &lands, crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
        if !put_cards(game, d, seat, &rest, crate::card::PutCards::Exiled) {
            return None;
        }
    }
    Some(())
}
