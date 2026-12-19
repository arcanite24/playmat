//! Trial // Error: Trial - "Return all creatures blocking or blocked by target creature to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrialError.TrialEffect", apply)];

/// Collects every creature currently blocking or blocked by the target creature and returns them to their owners'
/// hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let mut to_hand: Vec<ObjId> = Vec::new();
    let blockers_of_target: Vec<ObjId> = game.obj(creature).blocking.clone();
    for &attacker in &blockers_of_target {
        if game.obj(attacker).zone == Zone::Battlefield && !to_hand.contains(&attacker) {
            to_hand.push(attacker);
        }
    }
    let is_attacker = game.combat_groups.iter().any(|g| g.attacker == creature && g.left.is_none());
    if is_attacker {
        for &perm in game.battlefield.iter() {
            if !game.obj(perm).phased_out
                && game.obj(perm).blocking.contains(&creature)
                && !to_hand.contains(&perm)
            {
                to_hand.push(perm);
            }
        }
    }
    for o in to_hand {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Hand);
        }
    }
    Some(())
}
