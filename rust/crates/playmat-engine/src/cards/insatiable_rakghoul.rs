//! Insatiable Rakghoul: "Insatiable Rakghoul enters the battlefield with a +1/+1 counter on it if a nonartifact
//! creature died this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InsatiableRakghoul.InsatiableRakghoulEffect", apply)];

/// Adds a +1/+1 counter as Insatiable Rakghoul enters if a nonartifact creature died this turn
/// (`InsatiableRakghoulWatcher`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let died = game.watch.dies.iter().any(|&(_, is_artifact, is_creature, _)| is_creature && !is_artifact);
    if died {
        add_counters_by(game, cx.source_id(), "+1/+1", 1, Some(cx.controller()));
    }
    Some(())
}
