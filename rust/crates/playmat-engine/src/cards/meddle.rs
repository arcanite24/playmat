//! Meddle: "If target spell has only one target and that target is a creature, change that spell's target to another
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Meddle.MeddleEffect", apply)];

/// Checks that target spell has exactly one target and that target is a creature on the battlefield; if so, forces
/// changing that spell's target to another legal target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().position(|s| s.card == spell && s.ability.is_none()) else {
        return Some(());
    };
    let mut count = 0usize;
    let mut only_target = None;
    for group in &game.stack[at].targets {
        for &t in group {
            count += 1;
            if count > 1 {
                return Some(());
            }
            only_target = Some(t);
        }
    }
    if count != 1 {
        return Some(());
    }
    let Some(Target::Obj(target_id)) = only_target else { return Some(()) };
    if game.obj(target_id).zone != Zone::Battlefield || !game.has_type(target_id, CardType::Creature) {
        return Some(());
    }
    if !choose_new_targets(game, d, at, cx.controller(), true) {
        return None;
    }
    Some(())
}
