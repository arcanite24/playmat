//! Cerebral Vortex: "Target player draws two cards, then Cerebral Vortex deals damage to that player equal to the
//! number of cards they've drawn this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CerebralVortex.CerebralVortexEffect", apply)];

/// Deals damage to the target player equal to the number of cards they have drawn this turn (the draw 2 is a separate
/// effect before this one on the spell).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let amount = game.player(target).drawn as i32;
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Player(target), amount, false);
    }
    Some(())
}
