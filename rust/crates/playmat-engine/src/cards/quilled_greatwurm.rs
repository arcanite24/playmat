//! Quilled Greatwurm: "You may cast this card from your graveyard by removing six counters from among creatures you
//! control in addition to paying its other costs."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("QuilledGreatwurm.QuilledGreatwurmEffect", AsThough::Play(play))
        .filters(&["filter"])
        .in_any_zone()];

/// Allows casting this card from your graveyard for its mana cost plus removing six counters from among creatures
/// you control.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if id != cx.source || seat != cx.controller || o.owner != seat || o.zone != Zone::Graveyard {
        return None;
    }
    let filter = cx.filters.first()?.clone();
    let total_counters: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == seat && game.filter_matches(&filter, seat, Some(id), *p))
        .map(|p| game.obj(p).counters.iter().map(|(_, n)| (*n).max(0)).sum::<i32>())
        .sum();
    if total_counters < 6 {
        return None;
    }
    Some(PlayWay {
        mana: None,
        costs: vec![CostDef::RemoveCountersFromAmongCost {
            filter,
            counter: String::new(),
            amount: 6,
            max: 6,
            any_controller: false,
        }],
    })
}
