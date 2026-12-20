//! Parallel Evolution: "For each creature token on the battlefield, its controller creates a token that's a copy of
//! that creature. Flashback {4}{G}{G}{G}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ParallelEvolution.ParallelEvolutionEffect", apply)];

/// Creates a token copy of each creature token currently on the battlefield under that token's controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let tokens: Vec<(ObjId, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter_map(|p| {
            let o = game.obj(p);
            if o.token && game.has_type(p, CardType::Creature) {
                Some((p, o.controller))
            } else {
                None
            }
        })
        .collect();
    for (perm, controller) in tokens {
        token_copy(game, d, perm, controller, None);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
