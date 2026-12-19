//! Auditore Ambush: "Target player searches their library and/or graveyard for a card named Ezio, Blade of Vengeance,
//! reveals it, and puts it into their hand. If they search their library this way, they shuffle."

use super::*;
use crate::card::{Filter, Pred};

const EZIO: &str = "Ezio, Blade of Vengeance";

pub const HANDLERS: &[Handler] = &[Handler::effect("AuditoreAmbush.AuditoreAmbushEffect", apply)];

/// Targeted player may search their library (then shuffle), and if nothing was found may search their graveyard;
/// any found card is revealed and put into their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let filter = Filter::of(vec![Pred::Name { n: EZIO.into() }]);
    let mut card_found: Option<ObjId> = None;
    let mut need_shuffle = false;

    if choose_use(game, d, p, "Search your library for a card named Ezio, Blade of Vengeance?")? {
        let found = search_library(game, d, p, &filter, 0, 1, cx.source_id())?;
        card_found = found.first().copied();
        need_shuffle = true;
    }

    if card_found.is_none()
        && choose_use(game, d, p, "Search your graveyard for a card named Ezio, Blade of Vengeance?")?
    {
        let gy = game.player(p).graveyard.clone();
        let possible: Vec<ObjId> = gy.iter().copied().filter(|c| game.obj(*c).name() == EZIO).collect();
        if !gy.is_empty() {
            let chosen = choose_cards(game, d, p, &gy, &possible, 0, 1, EZIO)?;
            card_found = chosen.first().copied();
        }
    }

    if let Some(card) = card_found {
        let from_zone = game.obj(card).zone;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, from_zone)],
        });
        game.move_to(card, Zone::Hand);
    }

    if need_shuffle {
        let mut library = game.player(p).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }

    Some(())
}
