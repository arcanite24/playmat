//! Pious Kitsune: "At the beginning of your upkeep, put a devotion counter on Pious Kitsune. Then if a creature named
//! Eight-and-a-Half-Tails is on the battlefield, you gain 1 life for each devotion counter on Pious Kitsune. {T},
//! Remove a devotion counter from Pious Kitsune: You gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PiousKitsune.PiousKitsuneEffect", apply)];

/// Puts a devotion counter on Pious Kitsune; if a creature named Eight-and-a-Half-Tails is on the battlefield, the
/// controller gains 1 life for each devotion counter on Pious Kitsune.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if cx.source_on_battlefield(game) {
        add_counters_by(game, src, "devotion", 1, Some(you));
    }
    let has_eight = game.battlefield.iter().any(|&p| {
        !game.obj(p).phased_out
            && game.has_type(p, CardType::Creature)
            && game.obj(p).name() == "Eight-and-a-Half-Tails"
    });
    if has_eight && cx.source_on_battlefield(game) {
        let life = game.obj(src).counter("devotion");
        if life > 0 {
            gain_life(game, you, life);
        }
    }
    Some(())
}
