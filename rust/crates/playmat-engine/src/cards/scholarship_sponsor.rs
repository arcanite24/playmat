//! Scholarship Sponsor: "When Scholarship Sponsor enters, each player who controls fewer lands than the player who
//! controls the most lands searches their library for a number of basic land cards less than or equal to the
//! difference, puts those cards onto the battlefield tapped, then shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScholarshipSponsor.ScholarshipSponsorEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Counts lands controlled by each player and lets each player behind the leader search for up to the difference in
/// basic land cards, put them onto the battlefield tapped, and shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(basic_land_filter) = cx.filters.first().cloned() else { return Some(()) };
    let seats = game.seats();
    let mut counts = vec![0i32; seats];
    for &p in game.battlefield.iter() {
        if !game.obj(p).phased_out && game.has_type(p, CardType::Land) {
            let ctrl = game.obj(p).controller;
            if ctrl < seats {
                counts[ctrl] += 1;
            }
        }
    }
    let max_lands = counts.iter().copied().max().unwrap_or(0);
    if max_lands < 1 {
        return Some(());
    }
    for offset in 0..seats {
        let seat = (you + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let diff = max_lands - counts[seat];
        if diff < 1 {
            continue;
        }
        let e = EffectDef::SearchLibraryEffect {
            filter: basic_land_filter.clone(),
            min: 0,
            max: diff as usize,
            to: crate::card::PutCards::BattlefieldTapped,
            optional: false,
            target_controller: false,
        };
        cx.run_as(game, d, &[e], seat);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
