//! Golden Guardian: "{2}: Golden Guardian fights another target creature you control. When Golden Guardian dies this
//! turn, return it to the battlefield transformed under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GoldenGuardian.GoldenGuardianDelayedTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new GoldenGuardianReturnEffect(), false, StaticFilters.FILTER_PERMANENT)",
        is_source,
    ),
    Handler::effect("GoldenGuardian.GoldenGuardianReturnEffect", return_transformed),
];

/// Matches `GoldenGuardianDelayedTriggeredAbility.checkTrigger`: the permanent that died is this delayed trigger's
/// source object (matching its stack-moment zone-change counter plus the graveyard transition).
fn is_source(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    let Some((died, _)) = item.died else { return false };
    died == dt.source.0 && game.obj(died).zone == Zone::Graveyard && game.obj(died).zcc == dt.source.1 + 1
}

/// Returns Golden Guardian from the graveyard to the battlefield transformed (untapped) under your control.
fn return_transformed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    super::ojer_taq_deepest_foundation::return_transformed(game, d, cx, false)
}
