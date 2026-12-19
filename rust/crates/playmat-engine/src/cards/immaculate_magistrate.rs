//! Immaculate Magistrate: "{T}: Put a +1/+1 counter on target creature for each Elf you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImmaculateMagistrate.ImmaculateMagistrateEffect", apply)];

/// Counts Elves you control and puts that many +1/+1 counters on the target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Elf"))
        .count() as i32;
    if count > 0 {
        add_counters_by(game, target, "+1/+1", count, Some(you));
    }
    Some(())
}
