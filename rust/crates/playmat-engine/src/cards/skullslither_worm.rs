//! Skullslither Worm: "When Skullslither Worm enters, each opponent discards a card. For each opponent who can't,
//! put two +1/+1 counters on Skullslither Worm."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkullslitherWorm.SkullslitherWormEffect", apply)];

/// Has each opponent discard a card; for each opponent who cannot discard, puts two +1/+1 counters on Skullslither
/// Worm if it is still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut missed = 0;
    for opp in game.opponents_of(you) {
        let discarded = discard(game, d, opp, 1);
        if d.stopped() {
            return None;
        }
        if discarded.is_empty() {
            missed += 1;
        }
    }
    if missed > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, src, "+1/+1", missed * 2, Some(you));
    }
    Some(())
}
