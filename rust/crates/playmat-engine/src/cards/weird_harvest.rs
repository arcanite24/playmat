//! Weird Harvest: "Each player may search their library for up to X creature cards, reveal those cards, put them
//! into their hand, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("WeirdHarvest.WeirdHarvestEffect", apply)];

/// If X > 0, each player in turn order starting with the controller may search their library for up to X creature
/// cards, reveal them, and put them into their hand; then each player who searched shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let you = cx.controller();
    let seats = game.seats();
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }]);
    let mut using_players: Vec<Seat> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let msg = format!("Search your library for up {x} creature cards and put them into your hand?");
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        using_players.push(p);
        let chosen = search_library(game, d, p, &filter, 0, x as usize, cx.source_id())?;
        if !chosen.is_empty() {
            let mut moved = Vec::new();
            for c in chosen {
                if game.obj(c).zone == Zone::Library {
                    game.move_to(c, Zone::Hand);
                    moved.push((c, Zone::Hand));
                }
            }
            if !moved.is_empty() {
                game.revealed.push(crate::state::Revealed {
                    source: cx.source_id(),
                    zcc: cx.source.1,
                    paren: false,
                    cards: moved,
                });
            }
        }
    }
    for p in using_players {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
