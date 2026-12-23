//! Greven, Predator Captain: "Greven, Predator Captain gets +X/+0, where X is the amount of life you've lost this
//! turn. Whenever Greven attacks, you may sacrifice another creature. If you do, you draw cards equal to that
//! creature's power and you lose life equal to that creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("GrevenPredatorCaptain.GrevenPredatorCaptainValue", life_lost_this_turn),
    Handler::effect("GrevenPredatorCaptain.GrevenPredatorCaptainEffect", apply)
        .filters(&["StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE"]),
];

fn life_lost_this_turn(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).life_lost
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let eligible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, you, Some(src), id))
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let chosen = pick_objects(game, d, you, &eligible, 0, 1)?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let (power, toughness) = game.power_toughness(perm);
    sacrifice(game, perm);
    if power > 0 {
        draw(game, you, power as usize);
    }
    if toughness > 0 {
        lose_life_by(game, you, toughness, Some(src), false);
    }
    Some(())
}
