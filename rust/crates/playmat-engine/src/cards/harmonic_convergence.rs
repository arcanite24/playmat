//! Harmonic Convergence: "Put all enchantments on top of their owners' libraries."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HarmonicConvergence.HarmonicConvergenceEffect", apply)];

/// Each player in turn order puts all enchantments they own on top of their library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    for i in 0..seats {
        let seat = (controller + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        let to_lib: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| {
                let o = game.obj(*id);
                !o.phased_out && o.owner == seat && game.has_type(*id, CardType::Enchantment)
            })
            .collect();
        if !put_on_library(game, d, seat, &to_lib, true, true) {
            return None;
        }
    }
    Some(())
}
