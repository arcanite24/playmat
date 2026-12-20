//! Parting Thoughts: "Destroy target creature. You draw X cards and you lose X life, where X is the number of counters
//! on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PartingThoughts.PartingThoughtsEffect", apply)];

/// Destroys the targeted creature, then has the controller draw X cards and lose X life where X is the number of
/// counters that were on that creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let count: i32 = game.obj(target).counters.iter().map(|(_, v)| *v).sum();
    destroy_with(game, target, false);
    if count > 0 {
        draw(game, you, count as usize);
        lose_life_by(game, you, count, Some(cx.source_id()), false);
    }
    Some(())
}
