//! Natural Balance: "Each player who controls six or more lands chooses five lands they control and sacrifices the
//! rest. Each player who controls four or fewer lands may search their library for up to X basic land cards and put
//! them onto the battlefield, where X is five minus the number of lands they control. Then each player who searched
//! their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NaturalBalance.NaturalBalanceEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Balances lands: players with 6+ lands keep 5 and sacrifice the rest; players with 4 or fewer may search for up to
/// 5 minus their land count basic lands onto the battlefield; then players who searched shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let players: Vec<Seat> =
        (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    for &p in &players {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Land))
            .collect();
        if lands.len() > 5 {
            let keep = choose_cards(game, d, p, &lands, &lands, 5, 5, "lands to keep")?;
            for l in lands {
                if !keep.contains(&l) && game.obj(l).zone == Zone::Battlefield {
                    sacrifice(game, l);
                }
            }
        }
    }
    let Some(basic_filter) = cx.filters.first() else { return Some(()) };
    let mut to_shuffle = Vec::new();
    for &p in &players {
        let land_count = game
            .battlefield
            .iter()
            .filter(|&&o| game.obj(o).controller == p && game.has_type(o, CardType::Land))
            .count();
        if land_count < 5 {
            let amount = 5 - land_count;
            let message = format!(
                "Search your library for up to {} basic land cards and put them onto the battlefield?",
                amount
            );
            if choose_use(game, d, p, &message)? {
                let found = search_library(game, d, p, basic_filter, 0, amount, cx.source_id())?;
                for c in found {
                    put_onto_battlefield(game, d, c, p);
                    if d.stopped() {
                        return None;
                    }
                }
                to_shuffle.push(p);
            }
        }
    }
    for p in to_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
