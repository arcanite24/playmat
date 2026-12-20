//! Aether Snap: "Remove all counters from all permanents and exile all tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AetherSnap.AetherSnapEffect", apply)];

/// Removes all counters from every permanent on the battlefield, then exiles all tokens.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut tokens = Vec::new();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).token {
            tokens.push(p);
        }
        game.obj_mut(p).counters.clear();
    }
    for t in tokens {
        if game.obj(t).zone == Zone::Battlefield {
            game.move_to(t, Zone::Exile);
        }
    }
    Some(())
}
