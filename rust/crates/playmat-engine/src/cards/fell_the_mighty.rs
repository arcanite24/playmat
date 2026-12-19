//! Fell the Mighty: "Destroy all creatures with power greater than target creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FellTheMighty.FellTheMightyEffect", apply)];

/// Destroys all creatures on the battlefield with power strictly greater than the target creature's power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let threshold = game.power_toughness(target).0;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.has_type(p, CardType::Creature) && game.power_toughness(p).0 > threshold {
            destroy(game, p);
        }
    }
    Some(())
}
