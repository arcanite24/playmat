//! Collective Voyage: "Join forces - Starting with you, each player may pay any amount of mana. Each player searches
//! their library for up to X basic land cards, where X is the total amount of mana paid this way, puts them onto the
//! battlefield tapped, then shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CollectiveVoyage.CollectiveVoyageEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Each living player in turn order starting with the controller may pay any amount of generic mana. If the total paid
/// is greater than zero, each player searches for up to that many basic lands and puts them onto the battlefield
/// tapped; then every player shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let order: Vec<Seat> = (0..game.seats())
        .map(|offset| (cx.controller() + offset) % game.seats())
        .filter(|s| !game.player(*s).lost)
        .collect();
    let mut x_sum: usize = 0;
    for &p in &order {
        let q = Query::Amount { min: 0, max: i32::MAX };
        let n = loop {
            match ask(game, d, p, &q) {
                Answer::Int(n) if n >= 0 => break n,
                Answer::Bool(false) => break 0,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if n > 0 {
            if let Ok(cost) = ManaCost::parse(&format!("{{{n}}}")) {
                if pay_mana(game, d, p, &cost) {
                    x_sum = x_sum.saturating_add(n as usize);
                } else if d.stopped() {
                    return None;
                }
            }
        }
    }
    let mut to_battlefield: Vec<(Seat, ObjId)> = Vec::new();
    if x_sum > 0 {
        let filter = &cx.filters[0];
        for &p in &order {
            let found = search_library(game, d, p, filter, 0, x_sum, cx.source_id())?;
            for c in found {
                to_battlefield.push((p, c));
            }
        }
    }
    for (p, c) in to_battlefield {
        if game.obj(c).zone == Zone::Library {
            enter_battlefield(game, d, c, p, false);
            if game.obj(c).zone == Zone::Battlefield {
                game.obj_mut(c).tapped = true;
            }
        }
    }
    for &p in &order {
        let mut library = game.player(p).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
