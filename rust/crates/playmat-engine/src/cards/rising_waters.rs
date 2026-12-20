//! Rising Waters: "Lands don't untap during their controllers' untap steps. At the beginning of each player's upkeep,
//! that player untaps a land they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RisingWaters.RisingWatersUntapEffect", apply)
    .filters(&["StaticFilters.FILTER_CONTROLLED_PERMANENT_LAND"])];

/// Active player targets a land they control and untaps it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let def = TargetDef::TargetPermanent {
        filter: cx.filters[0].clone(),
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let Some(chosen) = choose_target_by(
        game,
        d,
        player,
        player,
        &def,
        Some(cx.source_id()),
        "that player untaps a land they control",
        false,
        true,
    ) else {
        return if d.stopped() { None } else { Some(()) };
    };
    for t in chosen {
        if let Target::Obj(land) = t {
            if game.obj(land).zone == Zone::Battlefield {
                untap_permanent(game, land);
            }
        }
    }
    Some(())
}
