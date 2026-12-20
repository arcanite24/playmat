//! Feint: "Tap all creatures blocking target attacking creature. Prevent all combat damage that would be dealt this
//! turn by that creature and each creature blocking it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Feint.FeintEffect", apply)];

/// Taps each creature blocking the target attacking creature and prevents combat damage dealt by each of them this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    if game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let blockers = game.obj(attacker).blocked_by.clone();
    let turn = game.turn;
    game.prevent_combat_from.retain(|(_, _, t)| *t == turn);
    for b in blockers {
        if game.obj(b).zone == Zone::Battlefield {
            tap(game, b);
            let zcc = game.obj(b).zcc;
            game.prevent_combat_from.push((b, zcc, turn));
        }
    }
    Some(())
}
