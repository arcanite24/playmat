//! The Ghoul, Gunslinger: "Whenever The Ghoul or another nontoken Zombie or Mutant you control dies, target
//! player gets two rad counters. If that player is you, create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheGhoulGunslinger.TheGhoulGunslingerEffect", apply).tokens(&["TreasureToken"]),
];

/// Gives the targeted player two rad counters; if that player is the controller, creates a Treasure token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let counters = &mut game.player_mut(target).counters;
    match counters.iter_mut().find(|(n, _)| n == "rad") {
        Some((_, k)) => *k += 2,
        None => counters.push(("rad".to_string(), 2)),
    }
    if target == you {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
