//! Lockjaw Snapper: "When Lockjaw Snapper dies, put a -1/-1 counter on each creature with a -1/-1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LockjawSnapper.LockjawSnapperEffect", apply)];

/// Puts a -1/-1 counter on each creature on the battlefield that already has a -1/-1 counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.has_type(*o, CardType::Creature)
                && game.obj(*o).counters.iter().any(|(name, v)| name == "-1/-1" && *v > 0)
        })
        .collect();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            put_counters(game, c, "-1/-1", 1, you);
        }
    }
    Some(())
}
